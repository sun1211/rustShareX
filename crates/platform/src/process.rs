//! `ProcessRunner`: start a program from an argument vector, never from a shell string (convention §11).
//!
//! Original: `Process.Start` / `ProcessStartInfo` in `ShareX.HelpersLib` and the FFmpeg runner in
//! `ShareX.ScreenCaptureLib`. Ported from: `$TS packages/core/src/interfaces/system.ts` (ProcessRunner).

use crate::error::PlatformResult;
use std::path::PathBuf;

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

/// A running process.
pub trait Process: Send {
    /// Writes to standard input (FFmpeg `q`).
    fn write_stdin(&mut self, bytes: &[u8]) -> PlatformResult<()>;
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
