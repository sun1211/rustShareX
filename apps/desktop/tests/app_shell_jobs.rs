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
//!
//! Exit with a task still running or waiting asks first (`docs/architect.md` section 9.12: "running tasks … → `NeedsForce` →
//! shell prompt"; convention section 11.4: a capture is never lost).
//! Covers: [FS-04-01] [FS-01-05]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use serde_json::json;
use sharex_desktop::app::{DesktopApp, LaunchQueue, ShowIntent};
use sharex_desktop::compose::compose;
use sharex_desktop::logging::Logger;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use sx_contracts::flags::AfterCaptureTasks;
use sx_contracts::ids::TaskId;
use sx_contracts::jobs::JobKind;
use sx_contracts::origin::Origin;
use sx_feature_tasks::{AwaitKind, TaskState, TasksState};
use sx_kernel::Request;
use sx_kernel::scheduler::SystemClock;
use sx_platform::bundle::Platform;
use sx_platform::fake::{FakePaths, MemoryFileSystem, MemorySecureStore};
use sx_platform::native::desktop::tray::NativeTray;
use sx_raster::RgbaImage;
use sx_shell::intents::Intent;
use sx_shell::prompts::{MessageBoxResult, PromptAnswer, PromptId};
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
    /// Where a capture's pixels wait for its task.
    pipeline: Arc<sx_feature_tasks::pipeline::Pipeline>,
    /// The egui context the shell was made with; its logic phase applies the answers.
    ctx: egui::Context,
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
    let pipeline = Arc::clone(&composed.pipeline);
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
        pipeline,
        ctx,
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

impl Rig {
    /// A capture that stops at the after-capture window: a task that is neither done nor failed, its pixels only in memory.
    fn start_waiting_task(&mut self) {
        self.pipeline
            .put_image(TaskId(1), RgbaImage::new(8, 8, vec![200; 8 * 8 * 4]).unwrap());
        let flags = AfterCaptureTasks::SHOW_AFTER_CAPTURE_WINDOW | AfterCaptureTasks::SAVE_IMAGE_TO_FILE;
        self.app
            .shell()
            .dispatcher()
            .dispatch(Request::new("tasks.start_image", Origin::Control).params(json!({
                "task": 1, "blob": 0, "afterCapture": flags.bits(),
            })))
            .expect("start the task");
        self.wait_for_task(TaskState::AwaitingUser(AwaitKind::AfterCapture));
    }

    /// The state of task 1.
    fn task_state(&mut self) -> Option<TaskState> {
        let view = self.app.shell().dispatcher().view();
        view.get::<TasksState>()
            .and_then(|tasks| tasks.queue.get(TaskId(1)).map(|t| t.state))
    }

    /// Pumps until task 1 is in `wanted` (10 s at most).
    fn wait_for_task(&mut self, wanted: TaskState) {
        let end = Instant::now() + Duration::from_secs(10);
        // The steps run on the runtime; their results arrive with the pump
        while self.task_state() != Some(wanted) {
            assert!(Instant::now() < end, "task 1 is {:?}", self.task_state());
            self.app.shell().dispatcher().pump(64);
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Presses `button` on the question box and runs one frame's worth of work. The ids of a fresh app's prompts are small, and
    /// an id that names no prompt is ignored.
    fn answer(&mut self, button: MessageBoxResult) {
        // Whichever id the one open question has
        for id in 0..8 {
            self.app
                .shell()
                .push_intent(Intent::AnswerPrompt(PromptId(id), PromptAnswer::Message(button)));
        }
        let ctx = self.ctx.clone();
        self.app.shell().logic(&ctx);
        self.app.run_shell_jobs();
    }
}

/// Covers: [FS-01-05] Exit while a capture waits for the user asks first; No keeps the app and the task
#[test]
fn exit_with_a_waiting_task_asks_and_no_keeps_the_app_open() {
    let mut rig = rig();
    rig.start_waiting_task();
    rig.run(JobKind::ExitShareX);
    assert!(!rig.quit.is_requested(), "the app quit without asking");
    rig.answer(MessageBoxResult::No);
    assert!(!rig.quit.is_requested(), "No must keep the app open");
    assert_eq!(
        rig.task_state(),
        Some(TaskState::AwaitingUser(AwaitKind::AfterCapture))
    );
    // A later Exit asks again instead of doing nothing
    rig.run(JobKind::ExitShareX);
    assert!(!rig.quit.is_requested());
    rig.answer(MessageBoxResult::Yes);
    assert!(rig.quit.is_requested(), "the second question was not there");
}

/// Covers: [FS-01-05] Yes on the question quits; pressing Exit twice still asks only once
#[test]
fn exit_with_a_waiting_task_and_yes_quits() {
    let mut rig = rig();
    rig.start_waiting_task();
    // Exit twice: one question, so one Yes is enough
    rig.run(JobKind::ExitShareX);
    rig.run(JobKind::ExitShareX);
    assert!(!rig.quit.is_requested(), "the app quit without asking");
    rig.answer(MessageBoxResult::Yes);
    assert!(rig.quit.is_requested());
}

/// Covers: [FS-01-05] A task that has ended is no reason to ask: Exit quits at once
#[test]
fn exit_after_the_task_has_ended_quits_at_once() {
    let mut rig = rig();
    rig.start_waiting_task();
    // The task ends by a stop, so nothing is left to lose
    rig.app
        .shell()
        .dispatcher()
        .dispatch(Request::new("tasks.stop", Origin::Ui).params(json!({ "task": 1 })))
        .expect("stop the task");
    rig.wait_for_task(TaskState::Stopped);
    rig.run(JobKind::ExitShareX);
    assert!(rig.quit.is_requested());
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
