//! The shell core runs with no UI at all (plan v6 card B2): this test crate has no egui in its tree (`cargo tree -p sx-shell-core
//! -e normal | grep -c egui` prints 0 is part of the card's verify), so everything below is the core alone.
//!
//! Covers: [CC-2] the shell split into a core and a drawing part.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use serde::Serialize;
use std::sync::Arc;
use std::time::Duration;
use sx_contracts::origin::Origin;
use sx_kernel::dispatcher::Request;
use sx_kernel::i18n::I18n;
use sx_kernel::inbox::InboxItem;
use sx_kernel::jobs::{JobSpec, Pool};
use sx_kernel::scheduler::{Clock, FakeClock};
use sx_kernel::{
    Command, CommandError, CommandMeta, CommandRequest, Ctx, Dispatcher, Feature, FeatureKind, InstallError,
    Installer, KernelBuilder, ReadView,
};
use sx_shell_core::intents::Intent;
use sx_shell_core::menus::MenuRow;
use sx_shell_core::{ShellCore, UiEvent, UiRequest, UiSide, ViewportKind};

/// What the job leaves behind.
#[derive(Clone, Default, Serialize)]
struct Outcome {
    /// Completions the job reported.
    done: u32,
}

/// Starts a job on the I/O pool; the job returns the completion command.
struct StartJob;

impl Command for StartJob {
    const ID: &'static str = "test.start";
    type Params = ();
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.test.start")
    }

    fn run(ctx: &mut Ctx, _: ()) -> Result<(), CommandError> {
        ctx.request_job(JobSpec {
            pool: Pool::Io,
            key: None,
            group: None,
            name: "testJob",
            // The pause makes the job really run on its pool and not inside the command
            run: Box::new(|_| {
                std::thread::sleep(Duration::from_millis(20));
                CommandRequest {
                    id: "test.done".into(),
                    params: serde_json::Value::Null,
                }
            }),
            failure: CommandRequest {
                id: "test.done".into(),
                params: serde_json::Value::Null,
            },
        });
        Ok(())
    }
}

/// The completion the job posts: one more `done`.
struct JobDone;

impl Command for JobDone {
    const ID: &'static str = "test.done";
    type Params = ();
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.test.done")
    }

    fn run(ctx: &mut Ctx, _: ()) -> Result<(), CommandError> {
        ctx.write::<Outcome, _>(|s| s.done += 1)?;
        Ok(())
    }
}

/// Refuses: what a tool does that cannot work on this machine.
struct Refuse;

impl Command for Refuse {
    const ID: &'static str = "test.refuse";
    type Params = ();
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.test.refuse")
    }

    fn run(_ctx: &mut Ctx, _: ()) -> Result<(), CommandError> {
        Err(CommandError::Failed {
            key: "error.capture".to_owned(),
            detail: String::new(),
        })
    }
}

/// Works itself and leaves the real work to [`Refuse`], as `jobs.run` does with the job of a menu row.
struct Forward;

impl Command for Forward {
    const ID: &'static str = "test.forward";
    type Params = ();
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.test.forward")
    }

    fn run(ctx: &mut Ctx, _: ()) -> Result<(), CommandError> {
        ctx.enqueue(CommandRequest {
            id: "test.refuse".into(),
            params: serde_json::Value::Null,
        });
        Ok(())
    }
}

/// The feature holding the counter and the commands.
struct JobFeature;

impl Feature for JobFeature {
    fn id(&self) -> &'static str {
        "job"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Core
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // The slice, then its commands
        ins.slice(true, Outcome::default())?;
        ins.command::<StartJob>()?;
        ins.command::<JobDone>()?;
        ins.command::<Refuse>()?;
        ins.command::<Forward>()
    }
}

/// A UI that draws nothing: it wants the windows it is told to want and records what the core asked of it.
#[derive(Default)]
struct NoUi {
    /// The wishes the "store" states every frame: (window, wanted).
    wishes: Vec<(ViewportKind, bool)>,
    /// The texts the core asked to put on the clipboard.
    copied: Vec<String>,
    /// The windows whose native window the core released.
    released: Vec<ViewportKind>,
}

impl UiSide for NoUi {
    fn shortcuts(&mut self, _rows: &dyn Fn() -> Vec<MenuRow>) -> Vec<Request> {
        // No key is ever pressed
        Vec::new()
    }

    fn copy_text(&mut self, text: String) {
        self.copied.push(text);
    }

    fn wishes(&mut self, _view: &ReadView) -> Vec<(ViewportKind, bool)> {
        self.wishes.clone()
    }

    fn release(&mut self, kind: ViewportKind) {
        self.released.push(kind);
    }
}

/// A core with the job feature on a clock the test moves.
fn core(clock: FakeClock) -> ShellCore {
    let kernel = KernelBuilder::new().add(JobFeature).build().expect("build");
    let dispatcher = Dispatcher::new(kernel.registry, kernel.store);
    ShellCore::new(dispatcher, Arc::new(clock), None, I18n::new()).expect("core")
}

/// A job started by a command runs on its pool, posts its completion, and the core's frame logic applies it: no window, no egui.
#[test]
fn a_job_runs_to_completion_with_no_ui() {
    let mut core = core(FakeClock::new());
    let mut ui = NoUi::default();
    core.push_intent(Intent::Run(Request::new("test.start", Origin::Ui)));
    // Frames until the completion has been applied, but not for ever
    let mut done = 0;
    // Each pass is one frame of the loop, with a short pause so the job's thread can run
    for _ in 0..400 {
        core.logic(&mut ui);
        done = core.dispatcher().view().get::<Outcome>().map_or(0, |o| o.done);
        // The completion arrived
        if done == 1 {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(done, 1, "the job's completion was not applied");
    // The job asked nothing of the windows: the one request is the main window, which is open from the start
    assert_eq!(
        core.take_requests(),
        vec![UiRequest::WantWindow(ViewportKind::Main)]
    );
}

/// A window that is wanted opens once, whatever number of frames repeat the wish; when it is no longer wanted it closes once and
/// its idle clock starts, so its native window is released a minute later and not before.
#[test]
fn wanting_a_window_emits_one_request_and_closing_it_starts_the_idle_clock() {
    let clock = FakeClock::new();
    let mut core = core(clock.clone());
    let mut ui = NoUi {
        wishes: vec![(ViewportKind::About, true)],
        ..NoUi::default()
    };
    // The main window is open from the start, so the UI is asked for it first
    assert_eq!(
        core.take_requests(),
        vec![UiRequest::WantWindow(ViewportKind::Main)]
    );
    // The wish is stated on three frames
    for _ in 0..3 {
        core.logic(&mut ui);
    }
    assert_eq!(
        core.take_requests(),
        vec![UiRequest::WantWindow(ViewportKind::About)]
    );
    assert!(core.viewports().is_open(ViewportKind::About));
    // The store stops wanting it: one request, and the idle clock starts now
    ui.wishes = vec![(ViewportKind::About, false)];
    // The wish is stated on three frames again
    for _ in 0..3 {
        core.logic(&mut ui);
    }
    assert_eq!(
        core.take_requests(),
        vec![UiRequest::CloseWindow(ViewportKind::About)]
    );
    assert!(!core.viewports().is_open(ViewportKind::About));
    assert!(core.viewports().next_release(clock.now()).is_some());
    // Not released before the minute is over, released once after it
    clock.advance(Duration::from_secs(59));
    core.logic(&mut ui);
    assert!(ui.released.is_empty(), "released early: {:?}", ui.released);
    clock.advance(Duration::from_secs(2));
    core.logic(&mut ui);
    core.logic(&mut ui);
    assert_eq!(ui.released, vec![ViewportKind::About]);
}

/// While the UI is down the core keeps going and keeps what the UI has to be told: a window that the store wants (a toast after
/// a task finished) is asked for once, held back, and handed over once when the UI is shown again, however many frames repeat the wish.
#[test]
fn a_task_that_finishes_with_the_ui_down_queues_one_toast_request() {
    let mut core = core(FakeClock::new());
    let mut ui = NoUi {
        wishes: vec![(ViewportKind::Toast, true)],
        ..NoUi::default()
    };
    core.on_event(UiEvent::UiDown);
    // The wish is stated on five frames while nobody can show a window
    for _ in 0..5 {
        core.logic(&mut ui);
    }
    assert!(
        core.take_requests().is_empty(),
        "a request was handed to a UI that is down"
    );
    // The UI is back: the one request is handed over, and only once
    core.on_event(UiEvent::FrameShown);
    assert_eq!(
        core.take_requests(),
        vec![
            UiRequest::WantWindow(ViewportKind::Main),
            UiRequest::WantWindow(ViewportKind::Toast)
        ]
    );
    core.logic(&mut ui);
    assert!(core.take_requests().is_empty());
}

/// The keys of the toasts on screen.
fn toast_keys(core: &ShellCore) -> Vec<String> {
    core.toasts()
        .items()
        .iter()
        .map(|t| t.message.key.clone())
        .collect()
}

/// Covers: [F-TASK-12] owner review 2026-12-28 #14: a menu row runs its job behind another command; a job that fails there is told
/// like one that fails at once.
#[test]
fn a_click_whose_work_fails_behind_another_command_is_told() {
    // The click itself works; the command it queued is the one that fails
    let mut core = core(FakeClock::new());
    let mut ui = NoUi::default();
    core.push_intent(Intent::Run(Request::new("test.forward", Origin::Ui)));
    core.logic(&mut ui);
    assert_eq!(toast_keys(&core), ["error.capture"]);
}

/// Covers: [F-TASK-12] owner review 2026-12-28 #14: a hotkey and a finished job reach the shell through its inbox; what fails there is
/// told too. A timer repeats by itself, so its failures stay in the log.
#[test]
fn what_fails_after_a_hotkey_or_a_job_is_told_and_a_timer_is_not() {
    // One arm per way in: (who asked, the command, what the user reads)
    for (origin, command, told) in [
        (Origin::Hotkey, "test.forward", vec!["error.capture"]),
        (Origin::Launch, "test.refuse", vec!["error.capture"]),
        (Origin::Job, "test.refuse", vec!["error.capture"]),
        (Origin::Timer, "test.refuse", vec![]),
    ] {
        let mut core = core(FakeClock::new());
        let mut ui = NoUi::default();
        core.sender().post(InboxItem {
            request: CommandRequest {
                id: command.into(),
                params: serde_json::Value::Null,
            },
            origin,
            stamp: None,
        });
        core.logic(&mut ui);
        assert_eq!(toast_keys(&core), told, "{origin:?}");
    }
}
