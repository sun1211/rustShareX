//! `Launcher`: opens URLs and paths and reveals files with the OS (`open`, `xdg-open`, `rundll32`, `explorer`).
//!
//! Original: `URLHelpers.OpenURL`, `FileHelpers.OpenFile`, `FileHelpers.OpenFolderWithFile`.
//! Ported from: the `Opener` of `$TS packages/node/src/node-process-launcher.ts`. The opener program runs from an argv
//! built by [`super::os`]; the runner is a seam so tests record the argv instead of opening windows.

use super::io_error;
use super::os::{self, Argv, Os};
use crate::error::{PlatformError, PlatformResult};
use crate::launcher::Launcher;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;

/// Runs one opener command to completion.
pub type OpenerRun = dyn Fn(&Argv) -> PlatformResult<()> + Send + Sync;

/// The command line Explorer understands for "show this file": the path alone is quoted. Quoting the whole argument, as
/// `Command` does for a path with a space, makes Explorer open Documents instead. `None` for every other program.
#[cfg(windows)]
pub(super) fn explorer_select(argv: &Argv) -> Option<String> {
    // Only the reveal of `os::reveal`
    if argv.program != "explorer.exe" {
        return None;
    }
    // A Windows path cannot hold a quote, so quoting it is enough
    let path = argv.args.first()?.strip_prefix("/select,")?;
    Some(format!("/select,\"{path}\""))
}

/// Runs `argv` for real: no shell, no inherited streams, and a non-zero exit is an error.
pub fn run_argv(argv: &Argv) -> PlatformResult<()> {
    // Windows: Explorer needs its own quoting, and its exit code says nothing
    #[cfg(windows)]
    // "Show this file" is the one command with its own quoting
    if let Some(argument) = explorer_select(argv) {
        use std::os::windows::process::CommandExt;
        Command::new(&argv.program)
            .raw_arg(argument)
            .status()
            .map_err(|e| io_error(&e, &argv.program))?;
        // Explorer was started; its exit code is 1 even when it worked
        return Ok(());
    }
    let status = super::hide_console(&mut Command::new(&argv.program))
        .args(&argv.args)
        .envs(argv.env.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| io_error(&e, &argv.program))?;
    // The opener reports "could not open" through its exit code
    if status.success() {
        Ok(())
    } else {
        Err(PlatformError::Io(format!(
            "{} exited with {status}",
            argv.program
        )))
    }
}

/// The launcher of this machine (or of a chosen OS with a chosen runner).
#[derive(Clone)]
pub struct NativeLauncher {
    os: Os,
    run: Arc<OpenerRun>,
}

impl NativeLauncher {
    /// The real opener of the current OS.
    pub fn new() -> Self {
        Self {
            os: Os::current(),
            run: Arc::new(run_argv),
        }
    }

    /// The argv of `os` handed to `run` (tests record them; nothing opens).
    pub fn with_runner(os: Os, run: Arc<OpenerRun>) -> Self {
        Self { os, run }
    }

    /// Fails with `NotFound` unless something exists at `path` (a dangling link counts as existing).
    fn require(path: &Path) -> PlatformResult<()> {
        match std::fs::symlink_metadata(path) {
            Ok(_) => Ok(()),
            Err(e) => Err(io_error(&e, &path.display().to_string())),
        }
    }
}

impl Default for NativeLauncher {
    fn default() -> Self {
        Self::new()
    }
}

impl Launcher for NativeLauncher {
    fn open_url(&self, url: &str) -> PlatformResult<()> {
        // Refuse anything that is not a plain web-like URL before any program starts
        let url = os::validate_url(url)?;
        (self.run)(&os::open_target(self.os, url))
    }

    fn open_path(&self, path: &Path) -> PlatformResult<()> {
        Self::require(path)?;
        (self.run)(&os::open_path(self.os, path))
    }

    fn reveal(&self, path: &Path) -> PlatformResult<()> {
        Self::require(path)?;
        (self.run)(&os::reveal(self.os, path))
    }
}
