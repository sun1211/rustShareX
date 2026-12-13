//! R-21: the jobs `OpenMainWindow`, `ToggleTrayMenu` and `ExitShareX` reach the desktop app.
//!
//! Spec (`docs/flow/04-job-dispatch.md`): "`OpenMainWindow` | activate main window", "`ToggleTrayMenu` | open the tray menu
//! at the cursor", "`ExitShareX` | force close (recording check)". They used to raise `ShellJob` and no feature handled
//! them, so a hotkey, the CLI or a workflow that ran one of them did nothing and no test noticed (every feature was
//! tested alone).
//!
//! The test drives the real path: `compose` (the whole catalog over an in-memory platform), the job table through
//! `jobs.run`, and the queue the app's frame drains. Only the OS side is fake.
//! Covers: [FS-04-01] [FS-01-05]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::json;
use sharex_desktop::compose::{Composed, compose};
use sharex_desktop::shell_jobs::AppJob;
use std::path::Path;
use std::sync::Arc;
use sx_contracts::jobs::JobKind;
use sx_contracts::origin::Origin;
use sx_kernel::Request;
use sx_kernel::runtime::{Runtime, RuntimeConfig};
use sx_kernel::scheduler::SystemClock;
use sx_platform::bundle::Platform;
use sx_platform::fake::{FakePaths, MemoryFileSystem, MemorySecureStore};

/// The app as `main` composes it, over an in-memory platform.
fn app() -> Composed {
    let fs = MemoryFileSystem::new();
    let mut platform = Platform::unsupported(Arc::new(fs), Arc::new(FakePaths::new("/p-root")));
    platform.secure_store = Arc::new(MemorySecureStore::new());
    let mut composed = compose(platform, Path::new("/p"), &|_| None).expect("compose");
    // The runtime the shell attaches in `Shell::new`
    let runtime = Runtime::new(RuntimeConfig::default(), Arc::new(SystemClock::new()), None)
        .expect("start the runtime");
    composed.dispatcher.attach_runtime(runtime);
    composed
}

/// Runs `job` the way a hotkey, the CLI or a workflow does.
fn run_job(composed: &mut Composed, job: JobKind) {
    composed
        .dispatcher
        .dispatch(
            Request::new("jobs.run", Origin::Ui)
                .params(json!({ "job": job.row().name, "mainWindow": false })),
        )
        .expect("the job runs");
    // Events reach their subscribers when the dispatcher pumps
    composed.dispatcher.pump(64);
}

/// Covers: [FS-04-01] each of the three jobs is handed to the app once, and no other job is
#[test]
fn the_open_main_window_toggle_tray_menu_and_exit_jobs_reach_the_app() {
    let mut composed = app();
    // 1. Each job arrives exactly once, as the app's own job, and is the only one in the queue
    for (job, expected) in [
        (JobKind::OpenMainWindow, AppJob::OpenMainWindow),
        (JobKind::ToggleTrayMenu, AppJob::ToggleTrayMenu),
        (JobKind::ExitShareX, AppJob::Exit),
    ] {
        run_job(&mut composed, job);
        assert_eq!(composed.shell_jobs.take(), vec![expected], "{job:?}");
        // The queue is empty once taken
        assert!(composed.shell_jobs.take().is_empty(), "{job:?} twice");
    }
    // 2. A shell job another feature owns is not the app's: History opens its own window
    run_job(&mut composed, JobKind::OpenHistory);
    assert!(composed.shell_jobs.take().is_empty());
}
