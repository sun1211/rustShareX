//! Native platform A (card R5-01): files, paths, folder watching, processes, launcher, sound, single instance,
//! policies, dialogs and the SQLite history database.
//!
//! Original: `System.IO`, `Process.Start`, `SoundPlayer`, `SingleInstanceManager`, `SystemOptions` and
//! `HistoryManagerSQLite` in the original ShareX. Ported from: `$TS packages/node/src/*` and
//! `apps/desktop/src/main/{single-instance,adapters/sound-player}.ts`.
//!
//! Everything here is safe Rust. What differs per OS (the argv of the opener, the sound player, the policy readers)
//! is a pure function in [`os`], so the Windows and Linux argv are unit-tested on any machine; only running them
//! is OS-bound.

pub mod dialogs;
#[cfg(unix)]
pub mod feed;
pub mod files;
pub mod guard;
pub mod history_db;
pub mod launcher;
pub mod os;
pub mod paths;
pub mod policy;
pub mod print;
pub mod process;
pub mod single_instance;
pub mod sound;
pub mod watcher;

/// Windows: the app is a window program, so a console child would open a console window of its own; this prevents it.
/// Elsewhere there is nothing to hide.
pub(crate) fn hide_console(command: &mut std::process::Command) -> &mut std::process::Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW
        command.creation_flags(0x0800_0000);
    }
    command
}

#[cfg(test)]
mod tests;

use crate::error::PlatformError;
use std::io;

/// Maps an I/O failure to the platform error that names its cause (never a panic, never a lost reason).
#[allow(clippy::wildcard_enum_match_arm)] // `io::ErrorKind` is non-exhaustive
pub(crate) fn io_error(error: &io::Error, subject: &str) -> PlatformError {
    // The kind decides the variant; the subject names what was being done
    match error.kind() {
        io::ErrorKind::NotFound => PlatformError::NotFound(subject.to_owned()),
        io::ErrorKind::PermissionDenied => PlatformError::Permission(subject.to_owned()),
        io::ErrorKind::AlreadyExists => PlatformError::AlreadyExists(subject.to_owned()),
        io::ErrorKind::InvalidInput | io::ErrorKind::InvalidData => {
            PlatformError::Invalid(format!("{subject}: {error}"))
        }
        // Anything else keeps the OS message (the kind list is open-ended)
        _ => PlatformError::Io(format!("{subject}: {error}")),
    }
}
