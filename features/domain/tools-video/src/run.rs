//! Running FFmpeg for the video tools: start, replay the progress stream, honour a stop, keep the log tail.
//!
//! Original: `FFmpegCLIManager` (`Run`, `Close`). Ported from: `$TS packages/node/src/node-ffmpeg-runner.ts` and
//! `video-tools-service.ts` (`lastErrorLine`). This is a small copy of the recording feature's supervisor (a
//! feature cannot use another feature); it should move into a shared lib, see the R8-07 handoff. Progress is read live with
//! `Process::next_line`; a stop writes `q`, then kills the tree.

use std::time::{Duration, Instant};
use sx_contracts::cancel::Cancel;
use sx_ffmpeg::parse::{ProgressStreamParser, encode_percentage};
use sx_platform::error::PlatformError;
use sx_platform::process::{OutputStream, ProcessRunner, SpawnRequest};

/// How long one wait for output lasts before the stop flag is looked at again.
const POLL: Duration = Duration::from_millis(100);

/// How long FFmpeg gets to finish after `q` before its tree is killed.
const STOP_GRACE: Duration = Duration::from_millis(1500);

/// Most bytes of log kept; the tail is what explains a failure.
const MAX_LOG_BYTES: usize = 64 * 1024;

/// Why a run did not finish.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunError {
    /// The stop was requested before or during the run.
    Cancelled,
    /// The program could not be started.
    StartFailed,
}

/// A finished run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    /// Exit code; `None` when the process was killed.
    pub code: Option<i32>,
    /// The tail of standard error.
    pub log: String,
}

/// Runs `request` to the end; `on_progress` gets each percentage the progress stream reports when the duration is
/// known.
pub fn run(
    runner: &dyn ProcessRunner,
    request: SpawnRequest,
    cancel: &dyn Cancel,
    duration_ms: Option<u64>,
    on_progress: &mut dyn FnMut(f64),
) -> Result<Run, RunError> {
    // A stop that came first starts nothing
    if cancel.is_cancelled() {
        return Err(RunError::Cancelled);
    }
    let mut process = runner.spawn(request).map_err(|_| RunError::StartFailed)?;
    // A stop right after launch kills the tree and reaps it
    if cancel.is_cancelled() {
        let _ = process.kill_tree();
        let _ = process.wait();
        // Stopped before it did anything
        return Err(RunError::Cancelled);
    }
    // Live loop: each line is handled as it arrives, so progress is reported while FFmpeg runs
    let mut parser = ProgressStreamParser::new();
    let mut stop_sent: Option<Instant> = None;
    // One pass per line or poll timeout until the streams close
    loop {
        // A stop asks FFmpeg to finish with `q` on stdin, then kills the tree when it ignores the request
        if cancel.is_cancelled() {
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
        // What the next read brought
        match process.next_line(POLL) {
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
            // Standard error lines are collected by `wait` into the log
            Ok(Some(_)) => {}
            // Nothing printed in time: look at the stop flag again
            Err(PlatformError::TimedOut) => {}
            // Both streams closed: the process is ending
            Ok(None) => break,
            // A broken pipe is a failed run
            Err(_) => return Err(RunError::StartFailed),
        }
    }
    let output = process.wait().map_err(|_| RunError::StartFailed)?;
    // A stop during the run discards the result
    if cancel.is_cancelled() {
        return Err(RunError::Cancelled);
    }
    Ok(Run {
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
