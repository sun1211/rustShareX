//! Running FFmpeg under supervision: start, replay the progress stream, honour cancel, bound the log.
//!
//! Original: `FFmpegCLIManager` (`Run`, `Close`, `DataReceived`). Ported from: `$TS packages/node/src/
//! node-ffmpeg-runner.ts` and `packages/core/src/services/video-tools-service.ts` (`lastErrorLine`). The process
//! API blocks in `wait`, so progress is replayed after the run and a stop kills the tree; see the R8-01 handoff.

use sx_contracts::cancel::Cancel;
use sx_ffmpeg::parse::{ProgressStreamParser, encode_percentage};
use sx_platform::process::{ProcessRunner, SpawnRequest};

/// Most bytes of log kept; the tail is what explains a failure.
pub const MAX_LOG_BYTES: usize = 64 * 1024;

/// Why a supervised run did not finish.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SuperviseError {
    /// The cancel token was set before or during the run; the process tree was killed when it had started.
    Cancelled,
    /// The program could not be started.
    StartFailed,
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
    // A stop that came first starts nothing
    if cancel.is_cancelled() {
        return Err(SuperviseError::Cancelled);
    }
    let mut process = runner.spawn(request).map_err(|_| SuperviseError::StartFailed)?;
    // A stop right after launch kills the whole tree and reaps it
    if cancel.is_cancelled() {
        let _ = process.kill_tree();
        let _ = process.wait();
        // Stopped before it started
        return Err(SuperviseError::Cancelled);
    }
    let output = process.wait().map_err(|_| SuperviseError::StartFailed)?;
    // A stop during the run discards the result
    if cancel.is_cancelled() {
        return Err(SuperviseError::Cancelled);
    }
    // Replay the `-progress pipe:1` stream: one callback per finished block
    let mut parser = ProgressStreamParser::new();
    // Every finished block
    for block in parser.push(&String::from_utf8_lossy(&output.stdout)) {
        // Only blocks with a time and a known duration give a percentage
        if let Some(percent) = block
            .out_time_ms
            .and_then(|ms| encode_percentage(ms, duration_ms))
        {
            on_progress(percent);
        }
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
