//! Running FFmpeg under supervision: start, replay the progress stream, honour cancel, bound the log.
//!
//! Original: `FFmpegCLIManager` (`Run`, `Close`, `DataReceived`). Ported from: `$TS packages/node/src/
//! node-ffmpeg-runner.ts` and `packages/core/src/services/video-tools-service.ts` (`lastErrorLine`). Progress is read live with
//! `Process::next_line`; a stop writes `q`, then kills the tree.

use std::time::{Duration, Instant};
use sx_contracts::cancel::{Cancel, CancelToken};
use sx_ffmpeg::parse::{ProgressStreamParser, encode_percentage, parse_input_start, parse_stderr_time};
use sx_ffmpeg::studio::FirstFrame;
use sx_platform::error::PlatformError;
use sx_platform::process::{OutputStream, ProcessRunner, SpawnRequest};

/// How long one wait for output lasts before the stop flag is looked at again.
const POLL: Duration = Duration::from_millis(100);

/// How long FFmpeg gets to finish after `q` before its tree is killed.
const STOP_GRACE: Duration = Duration::from_millis(1500);

/// Most bytes of log kept; the tail is what explains a failure.
pub const MAX_LOG_BYTES: usize = 64 * 1024;

/// Why a supervised run did not finish.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SuperviseError {
    /// The cancel token was set before or during the run; the process tree was killed when it had started.
    Cancelled,
    /// The program could not be started.
    StartFailed,
    /// No progress line showed up before the first-frame deadline; the tree was killed.
    NoFrame,
}

/// What a recording watches while FFmpeg runs.
pub struct Watch<'a> {
    /// How long FFmpeg gets to print its first progress line; `None` = unbounded.
    pub first_frame: Option<Duration>,
    /// Called once, at the first progress line, with what FFmpeg said about the time of the first frame.
    pub on_frame: &'a mut dyn FnMut(&FirstFrame),
}

/// True for FFmpeg's progress line (`frame=  12 ...` or `size=  256kB ...`).
pub fn is_progress_line(text: &str) -> bool {
    // Either key followed by optional blanks and a digit marks a progress line
    ["frame=", "size="].iter().any(|key| {
        text.match_indices(key).any(|(at, _)| {
            text.get(at + key.len()..)
                .is_some_and(|rest| rest.trim_start().starts_with(|c: char| c.is_ascii_digit()))
        })
    })
}

/// FFmpeg's failure text: the exit code and its last three lines that are not progress.
pub fn failure_text(code: Option<i32>, log: &str) -> String {
    // The newest three non-progress lines name the cause
    let mut lines: Vec<&str> = log
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !is_progress_line(l))
        .rev()
        .take(3)
        .collect();
    lines.reverse();
    let code = code.map_or_else(|| "none".to_owned(), |c| c.to_string());
    // Without a message only the code is known
    if lines.is_empty() {
        return format!("FFmpeg stopped with exit code {code}.");
    }
    format!("FFmpeg stopped with exit code {code}:\n{}", lines.join("\n"))
}

/// A finished run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Supervised {
    /// Exit code; `None` when the process was killed.
    pub code: Option<i32>,
    /// The tail of what FFmpeg wrote to standard error.
    pub log: String,
}

/// Runs `request` to the end. `on_progress` gets each percentage (0..=100) the progress stream reports, when
/// `duration_ms` is known.
pub fn run(
    runner: &dyn ProcessRunner,
    request: SpawnRequest,
    cancel: &dyn Cancel,
    duration_ms: Option<u64>,
    on_progress: &mut dyn FnMut(f64),
) -> Result<Supervised, SuperviseError> {
    // No graceful stop requested: only `cancel` ends the run early
    run_stoppable(
        runner,
        request,
        cancel,
        &CancelToken::default(),
        duration_ms,
        on_progress,
    )
}

/// Like [`run`], with a graceful `stop`: it writes `q`, waits for FFmpeg to finish the file and returns the result
/// (a `cancel` discards it instead).
pub fn run_stoppable(
    runner: &dyn ProcessRunner,
    request: SpawnRequest,
    cancel: &dyn Cancel,
    stop: &dyn Cancel,
    duration_ms: Option<u64>,
    on_progress: &mut dyn FnMut(f64),
) -> Result<Supervised, SuperviseError> {
    let mut none = |_: &FirstFrame| {};
    let watch = Watch {
        first_frame: None,
        on_frame: &mut none,
    };
    run_watched(runner, request, cancel, stop, duration_ms, on_progress, watch)
}

/// Like [`run_stoppable`], watching for the first progress line and failing when it is late.
pub fn run_watched(
    runner: &dyn ProcessRunner,
    request: SpawnRequest,
    cancel: &dyn Cancel,
    stop: &dyn Cancel,
    duration_ms: Option<u64>,
    on_progress: &mut dyn FnMut(f64),
    watch: Watch<'_>,
) -> Result<Supervised, SuperviseError> {
    let Watch {
        first_frame,
        on_frame,
    } = watch;
    let began = Instant::now();
    let mut framed = false;
    let mut first = FirstFrame::default();
    // A stop that came first starts nothing
    if cancel.is_cancelled() {
        return Err(SuperviseError::Cancelled);
    }
    let mut process = runner
        .spawn_guarded(request)
        .map_err(|_| SuperviseError::StartFailed)?;
    // A stop right after launch kills the whole tree and reaps it
    if cancel.is_cancelled() {
        let _ = process.kill_tree();
        let _ = process.wait();
        // Stopped before it started
        return Err(SuperviseError::Cancelled);
    }
    // Live loop: each line is handled as it arrives, so progress is reported while FFmpeg runs
    let mut parser = ProgressStreamParser::new();
    let mut stop_sent: Option<Instant> = None;
    // One pass per line or poll timeout until the streams close
    loop {
        // A stop asks FFmpeg to finish with `q` on stdin, then kills the tree when it ignores the request
        if cancel.is_cancelled() || stop.is_cancelled() {
            // First sight of the stop sends `q`; once the grace is over the tree is killed
            match stop_sent {
                None => {
                    let _ = process.write_stdin(b"q");
                    stop_sent = Some(Instant::now());
                }
                Some(at) if at.elapsed() >= STOP_GRACE => {
                    let _ = process.kill_tree();
                    break;
                }
                Some(_) => {}
            }
        }
        // No first frame in time: the capture never started
        if let Some(limit) = first_frame.filter(|_| !framed) {
            // Late: kill, reap and report
            if began.elapsed() >= limit {
                let _ = process.kill_tree();
                let _ = process.wait();
                // return Err(SuperviseError::NoFrame)
                return Err(SuperviseError::NoFrame);
            }
        }
        // What the next read brought
        match process.next_line(POLL) {
            // The first progress line of either stream means FFmpeg is capturing
            Ok(Some(line)) if !framed && is_progress_line(&line.text) => {
                framed = true;
                first.encoded_ms = parse_stderr_time(&line.text).unwrap_or(0);
                on_frame(&first);
                // A progress block of the stdout stream still feeds the percentage
                if line.stream == OutputStream::Stdout {
                    parser.push(&format!("{}\n", line.text));
                }
            }
            // Standard output carries the `-progress pipe:1` blocks, one callback per finished block
            Ok(Some(line)) if line.stream == OutputStream::Stdout => {
                // Every block this line finished
                for block in parser.push(&format!("{}\n", line.text)) {
                    // Only blocks with a time and a known duration give a percentage
                    if let Some(percent) = block
                        .out_time_ms
                        .and_then(|ms| encode_percentage(ms, duration_ms))
                    {
                        on_progress(percent);
                    }
                }
            }
            // Standard error lines are collected by `wait` into the log; the inputs name their start time there
            Ok(Some(line)) => first.input_start_s = parse_input_start(&line.text).or(first.input_start_s),
            // Nothing printed in time: look at the stop flag again
            Err(PlatformError::TimedOut) => {}
            // Both streams closed: the process is ending
            Ok(None) => break,
            // A broken pipe is a failed run
            Err(_) => return Err(SuperviseError::StartFailed),
        }
    }
    let output = process.wait().map_err(|_| SuperviseError::StartFailed)?;
    // A stop during the run discards the result
    if cancel.is_cancelled() {
        return Err(SuperviseError::Cancelled);
    }
    Ok(Supervised {
        code: output.code,
        log: tail(&String::from_utf8_lossy(&output.stderr)),
    })
}

/// The last [`MAX_LOG_BYTES`] of `text`, cut at a character boundary.
fn tail(text: &str) -> String {
    // Short text is kept whole
    if text.len() <= MAX_LOG_BYTES {
        return text.to_owned();
    }
    let mut start = text.len() - MAX_LOG_BYTES;
    // Move forward to a character boundary so the slice is valid UTF-8
    while !text.is_char_boundary(start) {
        start += 1;
    }
    text[start..].to_owned()
}

/// The last line that says what went wrong, else the last line, else "FFmpeg failed.".
pub fn last_error_line(log: &str) -> String {
    // `lines` handles LF and CRLF; blank lines carry nothing
    let lines: Vec<&str> = log.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    // Words that mark an error line (the `$TS` regex, case-insensitive)
    const MARKS: [&str; 7] = [
        "error",
        "invalid",
        "unable",
        "no such",
        "not found",
        "failed",
        "unknown",
    ];
    // Scan from the end: the newest explanation wins
    lines
        .iter()
        .rev()
        .find(|l| {
            let lower = l.to_lowercase();
            MARKS.iter().any(|m| lower.contains(m))
        })
        .or(lines.last())
        .map_or_else(|| "FFmpeg failed.".to_owned(), |l| (*l).to_owned())
}
