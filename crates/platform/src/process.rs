//! `ProcessRunner`: start a program from an argument vector, never from a shell string (convention §11).
//!
//! Original: `Process.Start` / `ProcessStartInfo` in `ShareX.HelpersLib` and the FFmpeg runner in
//! `ShareX.ScreenCaptureLib`. Ported from: `$TS packages/core/src/interfaces/system.ts` (ProcessRunner).

use crate::error::PlatformResult;
use std::path::PathBuf;
use std::time::Duration;

/// What to start. `program` is one executable path or name; `args` are passed as they are, one per entry.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpawnRequest {
    /// The executable.
    pub program: String,
    /// The arguments, unquoted: no shell sees them.
    pub args: Vec<String>,
    /// Extra environment variables.
    pub env: Vec<(String, String)>,
    /// Working directory.
    pub cwd: Option<PathBuf>,
}

/// What a finished process left behind.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProcessOutput {
    /// Exit code; `None` when the process was killed.
    pub code: Option<i32>,
    /// Everything written to standard output.
    pub stdout: Vec<u8>,
    /// Everything written to standard error.
    pub stderr: Vec<u8>,
}

/// Which stream a line came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputStream {
    /// Standard output.
    Stdout,
    /// Standard error (FFmpeg prints its progress here).
    Stderr,
}

/// One line a running process printed, without its terminator. A bare `\r` ends a line too: FFmpeg redraws its
/// progress line with `\r`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputLine {
    /// The stream the line was read from.
    pub stream: OutputStream,
    /// The text (invalid UTF-8 is replaced).
    pub text: String,
}

/// A running process.
pub trait Process: Send {
    /// Writes to standard input (FFmpeg `q`).
    fn write_stdin(&mut self, bytes: &[u8]) -> PlatformResult<()>;
    /// The next output line (either stream), waiting at most `timeout`. `Ok(None)` once both streams are closed and
    /// every line was handed out; `Err(TimedOut)` when the process is still running but printed nothing in time.
    /// Lines read here are still part of the output `wait` returns; after `wait` no more lines are handed out.
    fn next_line(&mut self, timeout: Duration) -> PlatformResult<Option<OutputLine>>;
    /// Blocks until the process ends and returns its output.
    fn wait(&mut self) -> PlatformResult<ProcessOutput>;
    /// Kills the process and every child it started.
    fn kill_tree(&mut self) -> PlatformResult<()>;
}

/// Starts processes.
pub trait ProcessRunner: Send + Sync {
    /// Starts `request`. An empty program or one containing NUL is `Invalid`; a missing one is `NotFound`.
    fn spawn(&self, request: SpawnRequest) -> PlatformResult<Box<dyn Process>>;
}

/// Cuts a byte stream into lines as it arrives: `\n`, `\r` and `\r\n` end a line, empty lines are dropped.
#[derive(Debug, Default)]
pub struct LineSplitter {
    /// Bytes of the line that has no terminator yet.
    pending: Vec<u8>,
}

impl LineSplitter {
    /// Feeds a chunk and returns the lines it completed.
    pub fn push(&mut self, chunk: &[u8]) -> Vec<String> {
        let mut lines = Vec::new();
        // Byte by byte, because a chunk can end in the middle of a line or of a `\r\n` pair
        for &byte in chunk {
            // A terminator closes the pending line; an empty one (from `\r\n`) is not a line
            if byte == b'\n' || byte == b'\r' {
                if !self.pending.is_empty() {
                    lines.push(String::from_utf8_lossy(&std::mem::take(&mut self.pending)).into_owned());
                }
            } else {
                self.pending.push(byte);
            }
        }
        lines
    }

    /// The last line when the stream ended without a terminator.
    pub fn finish(&mut self) -> Option<String> {
        // Nothing pending means the stream ended on a terminator
        if self.pending.is_empty() {
            return None;
        }
        Some(String::from_utf8_lossy(&std::mem::take(&mut self.pending)).into_owned())
    }
}
