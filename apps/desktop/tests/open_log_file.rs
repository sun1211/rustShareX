//! "Open log file" opens the log file, not the folder that holds it (FR-54, v4/03 B-5).
//!
//! Spec (`$TS` = commit `6f1119d1`): `apps/desktop/src/main/index.ts:1212` `openLogFile` launches `{ kind: "open-path", path:
//! services.logFile }`, the file itself; the Original About/Debug "Open log file" opens the log file
//! (`Program.PersonalFolder\Logs\ShareX-Log-yyyy-MM.txt`). The file is the month's (`logging.rs`, F-APP-21). Before the first
//! line of the month is written there is no file; the folder is then the nearest thing the OS can open.
//! Covers: [F-APP-21] [F-DBG-01]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sharex_desktop::app_host::DesktopHost;
use sharex_desktop::logging::current_log_name;
use std::path::Path;
use std::sync::Arc;
use sx_kernel::inbox::Inbox;
use sx_platform::fake::{FakeIntegration, LaunchCall, MemoryFileSystem, RecordingLauncher};
use sx_shell::host::AppHost;

/// A host over a launcher that checks paths against `fs`, with the personal folder `/p`.
fn host(fs: &MemoryFileSystem) -> (DesktopHost, RecordingLauncher) {
    let launcher = RecordingLauncher::with_fs(fs.clone());
    let (_inbox, sender) = Inbox::channel(None);
    let host = DesktopHost::new(
        Arc::new(launcher.clone()),
        Arc::new(FakeIntegration::new()),
        "/p".into(),
        sender,
    );
    (host, launcher)
}

/// Spec: with the month's file in the Logs folder, the file is what opens.
#[test]
fn open_log_file_opens_the_months_log_file() {
    // The Logs folder holds the month's file
    let fs = MemoryFileSystem::new();
    let file = Path::new("/p/Logs").join(current_log_name());
    fs.seed(&file, b"{}");
    let (host, launcher) = host(&fs);
    // The file is the one launch
    host.open_log_file();
    assert_eq!(launcher.calls(), [LaunchCall::Path(file)]);
}

/// Edge case (failure path): before the first line of the month there is no file, so the Logs folder opens instead.
#[test]
fn open_log_file_falls_back_to_the_folder_when_there_is_no_file_yet() {
    // The Logs folder exists with an older file only
    let fs = MemoryFileSystem::new();
    fs.seed(Path::new("/p/Logs/older.txt"), b"{}");
    let (host, launcher) = host(&fs);
    // The refused file launch is followed by the folder launch
    host.open_log_file();
    assert_eq!(launcher.calls(), [LaunchCall::Path("/p/Logs".into())]);
}
