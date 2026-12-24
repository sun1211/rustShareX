//! `ProcessRunner`: start a program from an argument vector, never from a shell string (convention §11).
//!
//! Original: `Process.Start` / `ProcessStartInfo` in `ShareX.HelpersLib` and the FFmpeg runner in
//! `ShareX.ScreenCaptureLib`. Ported from: `$TS packages/core/src/interfaces/system.ts` (ProcessRunner).

use crate::error::{PlatformError, PlatformResult};
use std::io::{Read, Write};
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

/// A process whose pipes belong to the caller, for streams that are not text (video frames). The reader and the writer
/// may live on their own threads: a slow reader makes the process wait instead of filling the memory.
pub struct PipedProcess {
    /// Standard input; dropping it tells the process that the input ended.
    pub stdin: Box<dyn Write + Send>,
    /// Standard output.
    pub stdout: Box<dyn Read + Send>,
    /// Ends the process, from any thread.
    pub control: Box<dyn ProcessControl>,
}

/// The end of a [`PipedProcess`]. Dropping it kills a process that still runs.
pub trait ProcessControl: Send + Sync {
    /// Blocks until the process ends. Its `stdout` is empty: the caller read it.
    fn wait(&self) -> PlatformResult<ProcessOutput>;
    /// Kills the process and every child it started; a blocked read or write of the pipes then ends.
    fn kill_tree(&self) -> PlatformResult<()>;
}

/// A place on this computer from which one other program reads what this app writes. Dropping it removes the place.
pub trait Feed: Send {
    /// What FFmpeg gets as its input.
    fn address(&self) -> &str;
    /// Waits at most `timeout` for the reader. A write to a reader that is gone, or that takes nothing for seconds, is an error.
    fn accept(self: Box<Self>, timeout: Duration) -> PlatformResult<Box<dyn Write + Send>>;
}

/// Starts processes.
pub trait ProcessRunner: Send + Sync {
    /// Starts `request`. An empty program or one containing NUL is `Invalid`; a missing one is `NotFound`.
    fn spawn(&self, request: SpawnRequest) -> PlatformResult<Box<dyn Process>>;
    /// Like [`Self::spawn`], for a program that would go on for ever: it is asked to finish with `q` when this app is gone,
    /// however it went. A runner without that help starts it plainly.
    fn spawn_guarded(&self, request: SpawnRequest) -> PlatformResult<Box<dyn Process>> {
        self.spawn(request)
    }
    /// Starts `request` with its pipes in the caller's hands; the same refusals as [`Self::spawn`].
    fn spawn_piped(&self, _request: SpawnRequest) -> PlatformResult<PipedProcess> {
        Err(PlatformError::Unsupported("process.pipes"))
    }
    /// Opens a [`Feed`] that only programs of this user can read.
    fn open_feed(&self) -> PlatformResult<Box<dyn Feed>> {
        Err(PlatformError::Unsupported("process.feed"))
    }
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
