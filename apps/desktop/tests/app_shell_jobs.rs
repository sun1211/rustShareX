//! R-21 on the real `DesktopApp`: the jobs `OpenMainWindow`, `ToggleTrayMenu` and `ExitShareX` act on the window, the tray
//! and the process when the app runs its frame.
//!
//! Spec (`docs/flow/04-job-dispatch.md`): "`OpenMainWindow` | activate main window", "`ToggleTrayMenu` | open the tray menu
//! at the cursor", "`ExitShareX` | force close (recording check)"; `$TS` `shell-jobs.ts` maps them to `showMainWindow`,
//! `popUpTrayMenu` and `requestExit`.
//!
//! The test builds the app the way `main` does (compose, real shell, `DesktopApp`) over the platform fakes, with the
//! state-only tray (`NativeTray`, no OS icon: `host` is `None`), runs each job through `jobs.run` and then the app's job
//! step. It checks what the OS side would be told: the tray got one request to pop the menu up, the show intent is set, the
//! quit intent is set. `wiring_shell_jobs.rs` covers the kernel half (job to queue); the real macOS menu and the exit while a
//! recording runs are E2E (`w3_mac_jobs`, `recording_bar`).
//! Covers: [FS-04-01] [FS-01-05]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use eframe::egui;
use serde_json::json;
use sharex_desktop::app::{DesktopApp, LaunchQueue, ShowIntent};
use sharex_desktop::compose::compose;
use sharex_desktop::logging::Logger;
use std::path::Path;
use std::sync::Arc;
use sx_contracts::jobs::JobKind;
use sx_contracts::origin::Origin;
use sx_kernel::Request;
use sx_kernel::scheduler::SystemClock;
use sx_platform::bundle::Platform;
use sx_platform::fake::{FakePaths, MemoryFileSystem, MemorySecureStore};
use sx_platform::native::desktop::tray::NativeTray;
use sx_shell::{QuitIntent, Shell};

/// The app and the handles a test reads what the job did through.
struct Rig {
    app: DesktopApp,
    /// The state-only tray the app was given: a job that pops the menu up leaves one request here.
    tray: NativeTray,
    /// What the app was asked to show.
    show: ShowIntent,
    /// Whether the app was asked to quit.
    quit: QuitIntent,
}

/// The app as `main` builds it, with no tray icon of the OS and no window.
fn rig() -> Rig {
    let mut platform = Platform::unsupported(
        Arc::new(MemoryFileSystem::new()),
        Arc::new(FakePaths::new("/p-root")),
    );
    // The settings save splits secrets off first, so a secret store must exist
    platform.secure_store = Arc::new(MemorySecureStore::new());
    let composed = compose(platform, Path::new("/p"), &|_| None).expect("compose");
    let (tray, shell_jobs, recorder) = (
        composed.tray.clone(),
        composed.shell_jobs.clone(),
        composed.recorder.clone(),
    );
    // A shell over an egui context nobody draws into: the jobs need no frame
    let ctx = egui::Context::default();
    let shell = Shell::new(&ctx, composed.dispatcher, Arc::new(SystemClock::new())).expect("shell");
    let (show, quit) = (ShowIntent::default(), shell.quit_intent());
    let mut app = DesktopApp::new(
        shell,
        show.clone(),
        tray.clone(),
        None,
        Arc::new(Logger::new(None)),
        false,
        LaunchQueue::default(),
    );
    app.set_shell_jobs(shell_jobs, recorder);
    Rig {
        app,
        tray,
        show,
        quit,
    }
}

impl Rig {
    /// Runs `job` the way a hotkey, the CLI or a workflow does, then lets the app's frame take what it queued.
    fn run(&mut self, job: JobKind) {
        let dispatcher = self.app.shell().dispatcher();
        dispatcher
            .dispatch(
                Request::new("jobs.run", Origin::Ui)
                    .params(json!({ "job": job.row().name, "mainWindow": false })),
            )
            .expect("the job runs");
        // Events reach their subscribers when the dispatcher pumps
        dispatcher.pump(64);
        self.app.run_shell_jobs();
    }
}

/// Covers: [FS-04-01] `ToggleTrayMenu` asks the tray to pop its menu up, once, and touches nothing else
#[test]
fn toggle_tray_menu_asks_the_tray_to_pop_the_menu_up_once() {
    let mut rig = rig();
    // 1. Nothing asked before the job
    assert!(!rig.tray.take_menu_request());
    // 2. The job leaves exactly one request on the tray
    rig.run(JobKind::ToggleTrayMenu);
    assert!(
        rig.tray.take_menu_request(),
        "the tray was asked to show its menu"
    );
    assert!(!rig.tray.take_menu_request(), "one job is one request");
    // 3. It did not show the window or quit
    assert!(!rig.show.take() && !rig.quit.is_requested());
}

/// Covers: [FS-04-01] `OpenMainWindow` shows the main window and does nothing else
#[test]
fn open_main_window_shows_the_window() {
    let mut rig = rig();
    assert!(!rig.show.take());
    rig.run(JobKind::OpenMainWindow);
    assert!(rig.show.take(), "the app was asked to show the main window");
    // The tray stays quiet and the app keeps running
    assert!(!rig.tray.take_menu_request() && !rig.quit.is_requested());
}

/// Covers: [FS-01-05] `ExitShareX` with nothing recording quits the app
#[test]
fn exit_sharex_with_no_recording_quits() {
    let mut rig = rig();
    assert!(!rig.quit.is_requested());
    rig.run(JobKind::ExitShareX);
    assert!(rig.quit.is_requested(), "the app was asked to quit");
}

/// Covers: [FS-04-01] a shell job another feature owns does not reach the app's window, tray or exit
#[test]
fn a_shell_job_of_another_feature_leaves_the_window_tray_and_exit_alone() {
    let mut rig = rig();
    rig.run(JobKind::OpenHistory);
    assert!(!rig.show.take() && !rig.tray.take_menu_request() && !rig.quit.is_requested());
}
