//! Commands of the `auto_capture` feature on the test kernel with the fake platform.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use sx_contracts::flags::AfterCaptureTasks;
use sx_contracts::ids::TaskId;
use sx_contracts::jobs::JobKind;
use sx_contracts::origin::Origin;
use sx_contracts::shared::task_list::{TaskList, TaskPhase, TaskRow};
use sx_feature_auto_capture::{
    AutoCapture, AutoCaptureState, OptionsSlice, Shot, ShotError, ShotKind, ShotSink,
};
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_kernel::{
    Command, CommandError, CommandMeta, Ctx, Feature, FeatureKind, InstallError, Installer, KernelBuilder,
};
use sx_platform::fake::FixtureScreenCapturer;

/// Records every shot instead of making a task of it.
#[derive(Default)]
struct Recorder {
    shots: Mutex<Vec<Shot>>,
}

impl ShotSink for Recorder {
    fn deliver(&self, shot: Shot) -> Result<(), ShotError> {
        self.shots.lock().unwrap().push(shot);
        Ok(())
    }
}

/// Stands in for the tasks feature: owns the shared task list.
struct StubTasks;

struct SetBusy;

impl Command for SetBusy {
    const ID: &'static str = "stub_tasks.set_busy";
    type Params = Value;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.stub_tasks.set_busy")
    }

    fn run(ctx: &mut Ctx, p: Value) -> Result<(), CommandError> {
        // The stub's single parameter says whether an upload is running.
        // A busy list holds one running task; an idle one is empty.
        let busy = p.get("busy").and_then(Value::as_bool).unwrap_or(false);
        ctx.write::<TaskList, _>(|l| {
            // Busy: one running upload; idle: none.
            l.rows = if busy {
                vec![TaskRow::new(TaskId(1), "u".into(), TaskPhase::Running, 0)]
            } else {
                Vec::new()
            };
        })
    }
}

impl Feature for StubTasks {
    fn id(&self) -> &'static str {
        "stub_tasks"
    }
    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }
    fn requires(&self) -> &'static [&'static str] {
        &[]
    }
    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        ins.slice(true, TaskList::default())?;
        ins.command::<SetBusy>()
    }
}

struct Rig {
    k: TestKernel,
    sink: Arc<Recorder>,
}

impl Rig {
    fn new() -> Self {
        Self::with_platform(fake_platform())
    }

    fn with_platform(p: sx_platform::bundle::Platform) -> Self {
        let sink = Arc::new(Recorder::default());
        let feature = AutoCapture::new(&p, sink.clone());
        let k = TestKernel::with(KernelBuilder::new().add(StubTasks).add(feature))
            .platform(p)
            .start()
            .unwrap();
        Self { k, sink }
    }

    fn ui(&mut self, id: &str, params: Value) -> Value {
        let out = self.k.dispatch_as(Origin::Ui, id, params).unwrap().output;
        self.k.settle().unwrap();
        out
    }

    /// Moves time in 100 ms steps, as the countdown does.
    fn run_ms(&mut self, ms: u64) {
        for _ in 0..ms / 100 {
            self.k.advance(Duration::from_millis(100)).unwrap();
        }
    }

    fn state(&self) -> AutoCaptureState {
        self.k.view().get::<AutoCaptureState>().unwrap().clone()
    }

    fn shots(&self) -> Vec<Shot> {
        self.sink.shots.lock().unwrap().clone()
    }
}

/// Covers: [F-AUTO-01]
#[test]
fn takes_a_full_screen_shot_every_interval_without_annotation() {
    // Setup: a 3 s interval and a task set that includes annotation.
    // Shots arrive at 1 s, 4 s and 7 s, never earlier.
    let mut r = Rig::new();
    r.ui("auto_capture.configure", json!({ "repeatTime": 3 }));
    let both = (AfterCaptureTasks::ANNOTATE_IMAGE | AfterCaptureTasks::COPY_IMAGE_TO_CLIPBOARD).bits();
    r.ui("auto_capture.start", json!({ "afterCapture": both }));
    r.run_ms(900);
    assert!(r.shots().is_empty());
    r.run_ms(100);
    assert_eq!(r.shots().len(), 1);
    r.run_ms(2900);
    assert_eq!(r.shots().len(), 1);
    r.run_ms(100);
    assert_eq!(r.shots().len(), 2);
    r.run_ms(3000);
    assert_eq!(r.shots().len(), 3);
    let shot = &r.shots()[0];
    assert_eq!(shot.kind, ShotKind::Fullscreen);
    assert_eq!((shot.image.width, shot.image.height), (320, 200));
    // Nobody can annotate; the clipboard task stays.
    assert_eq!(
        shot.after_capture,
        Some(AfterCaptureTasks::COPY_IMAGE_TO_CLIPBOARD.bits())
    );
    assert_eq!(r.state().count, 3);
}

/// Covers: [F-AUTO-01] a run that names no after-capture tasks carries none: the default task settings decide (`$TS`
/// `auto-capture-service.ts`: `settings = taskSettings ?? application.defaultTaskSettings`), not a list of the feature's own.
#[test]
fn a_run_that_names_no_after_capture_tasks_leaves_them_to_the_default_task_settings() {
    let mut r = Rig::new();
    r.ui("auto_capture.start", json!({}));
    r.run_ms(1000);
    assert_eq!(r.shots().len(), 1);
    // Nothing chosen: the host reads the document's tasks
    assert_eq!(r.shots()[0].after_capture, None);
}

/// Covers: [F-AUTO-01] boundary: a run that names an empty set of tasks keeps it empty (a value, not "none chosen").
#[test]
fn a_run_that_names_an_empty_set_of_tasks_keeps_it_empty() {
    let mut r = Rig::new();
    r.ui("auto_capture.start", json!({ "afterCapture": 0 }));
    r.run_ms(1000);
    assert_eq!(r.shots()[0].after_capture, Some(0));
}

/// Covers: [F-AUTO-03]
#[test]
fn a_stored_region_gives_a_cropped_custom_region_shot() {
    // A region is stored, then the first shot arrives after one second.
    let mut r = Rig::new();
    r.ui(
        "auto_capture.set_region",
        json!({ "region": { "x": 10, "y": 20, "width": 50, "height": 30 } }),
    );
    r.ui("auto_capture.start", json!({}));
    r.run_ms(1000);
    let shots = r.shots();
    assert_eq!(shots.len(), 1);
    assert_eq!(shots[0].kind, ShotKind::CustomRegion);
    assert_eq!((shots[0].image.width, shots[0].image.height), (50, 30));
}

/// Covers: [F-AUTO-02]
#[test]
fn waits_for_busy_tasks_and_ignores_them_when_not_asked_to() {
    let mut r = Rig::new();
    r.ui("stub_tasks.set_busy", json!({ "busy": true }));
    r.ui("auto_capture.start", json!({}));
    // Busy at 1 s and 2 s: postponed twice.
    r.run_ms(2000);
    assert!(r.shots().is_empty());
    r.ui("stub_tasks.set_busy", json!({ "busy": false }));
    r.run_ms(900);
    assert!(r.shots().is_empty());
    r.run_ms(100);
    assert_eq!(r.shots().len(), 1);

    // With waiting off the shot comes at once.
    let mut r = Rig::new();
    r.ui("stub_tasks.set_busy", json!({ "busy": true }));
    r.ui("auto_capture.configure", json!({ "waitUpload": false }));
    r.ui("auto_capture.start", json!({}));
    r.run_ms(1000);
    assert_eq!(r.shots().len(), 1);
}

/// Covers: [F-AUTO-02]
#[test]
fn status_counts_down_minimizes_and_refuses_a_second_start() {
    // Start minimizes and a second start is refused.
    // After the first shot, two seconds into the wait, one second is left.
    let mut r = Rig::new();
    r.ui("auto_capture.configure", json!({ "repeatTime": 3 }));
    assert_eq!(r.ui("auto_capture.start", json!({})), json!({ "started": true }));
    assert!(r.state().running && r.state().minimized);
    assert_eq!(r.ui("auto_capture.start", json!({})), json!({ "started": false }));
    r.run_ms(1000);
    r.run_ms(2000);
    let st = r.state();
    assert_eq!(st.count, 1);
    assert_eq!(st.seconds_left, 1);
    assert!(st.percent > 60.0 && st.percent < 100.0, "{}", st.percent);
    assert_eq!(r.ui("auto_capture.stop", json!({})), json!({ "stopped": true }));
    let st = r.state();
    assert!(!st.running && !st.minimized);
    // Stopping twice is harmless.
    assert_eq!(r.ui("auto_capture.stop", json!({})), json!({ "stopped": false }));
}

/// Covers: [F-AUTO-02]
#[test]
fn stopping_ends_the_shots_and_a_new_start_ignores_old_timers() {
    let mut r = Rig::new();
    r.ui("auto_capture.start", json!({}));
    r.run_ms(500);
    r.ui("auto_capture.stop", json!({}));
    r.run_ms(5000);
    assert!(r.shots().is_empty());
    // A stale tick of the first run, sent late, does nothing.
    r.ui("auto_capture.start", json!({}));
    let _ =
        r.k.dispatch_as(Origin::Timer, "auto_capture.tick", json!({ "generation": 1 }));
    r.k.settle().unwrap();
    assert!(r.shots().is_empty());
    r.run_ms(1000);
    assert_eq!(r.shots().len(), 1);
}

/// Covers: [F-AUTO-03]
#[test]
fn region_pick_stores_and_cancel_keeps_the_old_one() {
    let mut r = Rig::new();
    let region = json!({ "x": 1, "y": 2, "width": 30, "height": 40 });
    assert_eq!(
        r.ui("auto_capture.set_region", json!({ "region": region })),
        json!({ "stored": true })
    );
    assert_eq!(
        r.ui("auto_capture.set_region", json!({ "region": null })),
        json!({ "stored": false })
    );
    let stored = r.k.view().get::<OptionsSlice>().unwrap().0.region.unwrap();
    assert_eq!((stored.x, stored.y, stored.width, stored.height), (1, 2, 30, 40));
    // An empty rectangle is refused and changes nothing.
    let zero = json!({ "region": { "x": 0, "y": 0, "width": 0, "height": 5 } });
    assert!(
        r.k.dispatch_as(Origin::Ui, "auto_capture.set_region", zero)
            .is_err()
    );
    assert_eq!(
        r.k.view().get::<OptionsSlice>().unwrap().0.region.unwrap().width,
        30
    );
}

/// Covers: [F-AUTO-01]
#[test]
fn jobs_open_start_and_stop() {
    // The kernel names the command behind each job.
    let mut r = Rig::new();
    let handler = |r: &mut Rig, job| r.k.dispatcher().registry().handler_for(job).unwrap().to_owned();
    let open = handler(&mut r, JobKind::AutoCapture);
    let start = handler(&mut r, JobKind::StartAutoCapture);
    let stop = handler(&mut r, JobKind::StopAutoCapture);
    r.ui(&open, json!({}));
    assert_eq!(r.state().window_opens, 1);
    r.k.dispatch_as(Origin::Job, &start, json!({})).unwrap();
    assert!(r.state().running);
    r.k.dispatch_as(Origin::Job, &stop, json!({})).unwrap();
    assert!(!r.state().running);
}

/// Covers: [F-AUTO-01]
#[test]
fn configure_clamps_keeps_the_rest_and_fullscreen_drops_the_region() {
    // Out-of-range repeat times are clamped; other fields stay.
    // Fullscreen drops the region; a non-number is refused.
    let mut r = Rig::new();
    r.ui(
        "auto_capture.set_region",
        json!({ "region": { "x": 0, "y": 0, "width": 5, "height": 5 } }),
    );
    r.ui("auto_capture.configure", json!({ "repeatTime": 0 }));
    assert_eq!(r.k.view().get::<OptionsSlice>().unwrap().0.repeat_time, 1.0);
    r.ui("auto_capture.configure", json!({ "repeatTime": 999999 }));
    assert_eq!(r.k.view().get::<OptionsSlice>().unwrap().0.repeat_time, 86_400.0);
    r.ui("auto_capture.configure", json!({ "minimizeToTray": false }));
    let o = r.k.view().get::<OptionsSlice>().unwrap().0.clone();
    assert_eq!(
        (o.repeat_time, o.minimize_to_tray, o.wait_upload),
        (86_400.0, false, true)
    );
    assert!(o.region.is_some());
    r.ui("auto_capture.configure", json!({ "fullscreen": true }));
    assert!(r.k.view().get::<OptionsSlice>().unwrap().0.region.is_none());
    // Not a number: refused, value kept.
    assert!(
        r.k.dispatch_as(Origin::Ui, "auto_capture.configure", json!({ "repeatTime": "x" }))
            .is_err()
    );
}

/// Covers: [F-AUTO-01]
#[test]
fn a_failing_capture_ends_the_run_with_an_error_key() {
    // The screen denies capture, like macOS without permission.
    // The first shot fails and the run ends by itself.
    let p = fake_platform();
    let screen = FixtureScreenCapturer::from_folder(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/display-layouts/single"),
    )
    .unwrap();
    screen.set_screen_denied(true);
    let mut p = p;
    p.capturer = Arc::new(screen);
    let mut r = Rig::with_platform(p);
    r.ui("auto_capture.start", json!({}));
    r.run_ms(1000);
    let st = r.state();
    assert!(!st.running && !st.minimized);
    assert_eq!(st.last_error.as_deref(), Some("error.capture"));
    assert!(r.shots().is_empty());
    // Nothing more happens afterwards.
    r.run_ms(3000);
    assert!(r.shots().is_empty());
}

/// Covers: [F-AUTO-03]
#[test]
fn a_region_off_screen_fails_the_shot_instead_of_sending_nothing() {
    // A region beyond every display cannot be cropped.
    let mut r = Rig::new();
    r.ui(
        "auto_capture.set_region",
        json!({ "region": { "x": 5000, "y": 5000, "width": 10, "height": 10 } }),
    );
    r.ui("auto_capture.start", json!({}));
    r.run_ms(1000);
    assert!(!r.state().running);
    assert!(r.shots().is_empty());
}

/// Covers: [F-AUTO-01] owner review 2026-12-28 #14: a run that ends by itself after a failed shot says so
#[test]
fn a_run_that_a_failed_shot_ended_tells_the_user() {
    // The answer of the shot is given by hand: it failed
    let mut r = Rig::new();
    r.ui("auto_capture.start", json!({}));
    let generation = r.state().generation;
    let done =
        r.k.dispatch_as(
            Origin::Job,
            "auto_capture.shot_done",
            json!({ "generation": generation, "ok": false, "error": "error.capture" }),
        )
        .unwrap();
    assert!(!r.state().running);
    assert!(done.follow_ups.iter().any(|f| f.id == "notifications.show_tip"));
}
