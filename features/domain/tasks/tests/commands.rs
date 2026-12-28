//! The tasks feature on the test kernel: executors run as jobs, events fire, history and recovery get their
//! requests. Ported from: `$TS packages/core/test/services/task-service.test.ts` and `task-actions-service.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde::Serialize;
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use sx_contracts::events::capture::ImageCaptured;
use sx_contracts::events::tasks::TaskCompleted;
use sx_contracts::ids::{BlobId, TaskId};
use sx_contracts::jobs::JobKind;
use sx_contracts::origin::Origin;
use sx_feature_tasks::model::{AwaitKind, Decision, Outcome};
use sx_feature_tasks::registry::RegistryError;
use sx_feature_tasks::{
    FailKind, QueueIdle, StepCx, StepExecutor, StepRegistry, StepReport, StepSpec, TaskFinished, TaskRemoved,
    TaskState, TaskStatusChanged, Tasks, TasksState,
};
use sx_kernel::inbox::InboxItem;
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_kernel::{
    Command, CommandError, CommandMeta, CommandRequest, Ctx, Feature, FeatureKind, InstallError, Installer,
    KernelBuilder,
};
use sx_platform::fake::{FakeClock, LaunchCall, MemoryFileSystem, RecordingLauncher};
use sx_platform::fs::FileSystem;

/// What the stand-ins for history and recovery received.
#[derive(Clone, Default, Serialize)]
struct Recorded {
    history: Vec<Value>,
    cleanup: Vec<Value>,
}

/// Metadata of a stand-in command: any origin, reaction-safe.
fn any_meta(label: &'static str) -> CommandMeta {
    CommandMeta {
        origins: &Origin::ALL,
        reaction_safe: true,
        ..CommandMeta::new(label)
    }
}

/// Stands in for `history.record`.
struct RecordHistory;

impl Command for RecordHistory {
    const ID: &'static str = "history.record";
    type Params = Value;
    type Output = ();
    fn metadata() -> CommandMeta {
        any_meta("cmd.history.record")
    }
    fn run(ctx: &mut Ctx, p: Value) -> Result<(), CommandError> {
        ctx.write::<Recorded, _>(|r| r.history.push(p))
    }
}

/// Stands in for `recovery.cleanup`.
struct RecordCleanup;

impl Command for RecordCleanup {
    const ID: &'static str = "recovery.cleanup";
    type Params = Value;
    type Output = ();
    fn metadata() -> CommandMeta {
        any_meta("cmd.recovery.cleanup")
    }
    fn run(ctx: &mut Ctx, p: Value) -> Result<(), CommandError> {
        ctx.write::<Recorded, _>(|r| r.cleanup.push(p))
    }
}

/// Stands in for a capturer: announces a captured image with a chosen task id.
struct Capture;

impl Command for Capture {
    const ID: &'static str = "probe.capture";
    type Params = Value;
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.probe.capture")
    }
    fn run(ctx: &mut Ctx, p: Value) -> Result<(), CommandError> {
        ctx.emit(ImageCaptured {
            task: TaskId(p["task"].as_u64().unwrap_or(0)),
            blob: BlobId(1),
            after_capture: None,
            window_title: None,
            process_name: None,
            task_settings: None,
        });
        Ok(())
    }
}

/// The stand-in feature; it also records the events of the tasks feature.
#[derive(Default)]
struct Probe {
    statuses: Arc<Mutex<Vec<String>>>,
    completed: Arc<Mutex<Vec<(u64, bool)>>>,
    idle: Arc<AtomicUsize>,
    removed: Arc<Mutex<Vec<u64>>>,
    finished: Arc<Mutex<Vec<TaskFinished>>>,
}

impl Feature for Probe {
    fn id(&self) -> &'static str {
        "probe"
    }
    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }
    fn requires(&self) -> &'static [&'static str] {
        &[]
    }
    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // The probe's slice and the commands it needs.
        ins.slice(true, Recorded::default())?;
        ins.command::<RecordHistory>()?;
        ins.command::<RecordCleanup>()?;
        ins.command::<Capture>()?;
        // Each subscription records what it sees.
        let s = Arc::clone(&self.statuses);
        ins.subscribe::<TaskStatusChanged>(move |e, _v, _r| {
            s.lock().unwrap().push(format!("{}:{}", e.task.0, e.status));
        });
        let c = Arc::clone(&self.completed);
        ins.subscribe::<TaskCompleted>(move |e, _v, _r| c.lock().unwrap().push((e.task.0, e.ok)));
        let i = Arc::clone(&self.idle);
        // Count the idle announcements.
        ins.subscribe::<QueueIdle>(move |_e, _v, _r| {
            i.fetch_add(1, Ordering::SeqCst);
        });
        let r = Arc::clone(&self.removed);
        // Remember the removed ids.
        ins.subscribe::<TaskRemoved>(move |e, _v, _r| r.lock().unwrap().push(e.task.0));
        let f = Arc::clone(&self.finished);
        // Keep each finished event whole.
        ins.subscribe::<TaskFinished>(move |e, _v, _r| f.lock().unwrap().push(e.clone()));
        Ok(())
    }
}

/// An executor made of a closure.
struct FnExec<F>(F);

impl<F: Fn(&StepSpec, &StepCx) -> StepReport + Send + Sync> StepExecutor for FnExec<F> {
    fn run(&self, step: &StepSpec, cx: &StepCx) -> StepReport {
        (self.0)(step, cx)
    }
}

/// Registers a closure as the executor of `kind`.
fn exec(
    reg: &StepRegistry,
    kind: &str,
    f: impl Fn(&StepSpec, &StepCx) -> StepReport + Send + Sync + 'static,
) {
    reg.register(kind, Arc::new(FnExec(f))).unwrap();
}

/// The kernel with its handles.
struct Rig {
    k: TestKernel,
    reg: StepRegistry,
    launcher: RecordingLauncher,
    fs: MemoryFileSystem,
    statuses: Arc<Mutex<Vec<String>>>,
    completed: Arc<Mutex<Vec<(u64, bool)>>>,
    idle: Arc<AtomicUsize>,
    removed: Arc<Mutex<Vec<u64>>>,
    finished: Arc<Mutex<Vec<TaskFinished>>>,
}

/// 2023-11-14T22:13:20Z.
const T0: u64 = 1_700_000_000_000;

fn rig() -> Rig {
    // Fakes the feature can observe.
    let mut p = fake_platform();
    let launcher = RecordingLauncher::new();
    p.launcher = Arc::new(launcher.clone());
    let fs = MemoryFileSystem::new();
    p.fs = Arc::new(fs.clone());
    let tasks = Tasks::new(&p, Arc::new(FakeClock::new(T0, 0)));
    let reg = tasks.registry();
    let probe = Probe::default();
    let (statuses, completed, idle, removed, finished) = (
        Arc::clone(&probe.statuses),
        Arc::clone(&probe.completed),
        Arc::clone(&probe.idle),
        Arc::clone(&probe.removed),
        Arc::clone(&probe.finished),
    );
    let k = TestKernel::with(KernelBuilder::new().add(tasks).add(probe))
        .platform(p)
        .start()
        .unwrap();
    Rig {
        k,
        reg,
        launcher,
        fs,
        statuses,
        completed,
        idle,
        removed,
        finished,
    }
}

impl Rig {
    /// Adds a task of fixed steps; returns its id.
    fn add(&mut self, kinds: &[&str]) -> u64 {
        let steps: Vec<Value> = kinds.iter().map(|k| json!({ "kind": k })).collect();
        self.k
            .dispatch_as(
                Origin::Control,
                "tasks.add",
                json!({ "plan": { "fixed": steps }, "fileName": "a.png" }),
            )
            .unwrap();
        self.state().queue.records.last().unwrap().id.0
    }

    /// Runs a command as the control channel.
    fn run(&mut self, id: &str, params: Value) -> Result<(), CommandError> {
        self.k.dispatch_as(Origin::Control, id, params).map(|_| ())
    }

    /// The tasks slice.
    fn state(&self) -> TasksState {
        self.k.view().get::<TasksState>().unwrap().clone()
    }

    /// The state of a task.
    fn of(&self, id: u64) -> TaskState {
        self.state().queue.get(TaskId(id)).unwrap().state
    }

    /// Pumps until `cond` holds (10 s at most).
    fn wait(&mut self, what: &str, cond: impl Fn(&Rig) -> bool) {
        let end = Instant::now() + Duration::from_secs(10);
        // Poll: jobs finish on pool threads, their completions arrive through the inbox.
        while !cond(self) {
            assert!(Instant::now() < end, "timed out waiting for {what}");
            self.k.dispatcher().pump(256);
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// The recorded history and cleanup requests.
    fn recorded(&self) -> Recorded {
        self.k.view().get::<Recorded>().unwrap().clone()
    }
}

/// Covers: [F-TASK-01] [FS-07-01]
#[test]
fn kernel_runs_steps_in_order_and_announces_statuses() {
    let mut r = rig();
    let log = Arc::new(Mutex::new(Vec::new()));
    // Two executors that log their kind.
    for kind in ["a", "b"] {
        let log = Arc::clone(&log);
        exec(&r.reg, kind, move |s, _| {
            log.lock().unwrap().push(s.kind.clone());
            StepReport::done()
        });
    }
    let id = r.add(&["a", "b"]);
    r.k.settle().unwrap();
    assert_eq!(*log.lock().unwrap(), ["a", "b"]);
    assert_eq!(r.of(id), TaskState::Completed);
    // Preparing, Working, Completed, in that order.
    let seen: Vec<String> = r
        .statuses
        .lock()
        .unwrap()
        .iter()
        .map(|s| s.split(':').nth(1).unwrap().to_owned())
        .collect();
    assert_eq!(seen, ["Preparing", "Working", "Completed"]);
    assert_eq!(*r.completed.lock().unwrap(), [(id, true)]);
    assert_eq!(r.idle.load(Ordering::SeqCst), 1);
    // The task list other features read follows.
    let list =
        r.k.view()
            .get::<sx_contracts::shared::task_list::TaskList>()
            .unwrap()
            .clone();
    assert_eq!(list.rows.len(), 1);
}

/// Covers: [F-TASK-01] [FS-07-01]
#[test]
fn kernel_step_error_unknown_kind_and_panic_fail_the_task() {
    let mut r = rig();
    exec(&r.reg, "bad", |_, _| StepReport::fail("boom"));
    exec(&r.reg, "panics", |_, _| panic!("step exploded"));
    let bad = r.add(&["bad"]);
    let unknown = r.add(&["nobody"]);
    let panics = r.add(&["panics"]);
    r.k.settle().unwrap();
    assert_eq!(r.of(bad), TaskState::Failed(FailKind::Step));
    assert_eq!(r.state().queue.get(TaskId(bad)).unwrap().errors, ["boom"]);
    // No executor registered for the kind.
    assert_eq!(r.of(unknown), TaskState::Failed(FailKind::MissingExecutor));
    // A panic in a step is caught and fails only that task.
    assert_eq!(r.of(panics), TaskState::Failed(FailKind::Panic));
}

/// Covers: [F-TASK-01] [FS-07-01]
#[test]
fn kernel_second_executor_for_a_kind_is_refused() {
    let r = rig();
    exec(&r.reg, "a", |_, _| StepReport::done());
    let again = r.reg.register(
        "a",
        Arc::new(FnExec(|_: &StepSpec, _: &StepCx| StepReport::done())),
    );
    assert_eq!(again, Err(RegistryError::ExecutorExists("a".to_owned())));
}

/// Covers: [F-TASK-03] [FS-07-04]
#[test]
fn kernel_stop_signals_the_running_step_and_skips_later_ones() {
    let mut r = rig();
    let started = Arc::new(AtomicBool::new(false));
    let saw_cancel = Arc::new(AtomicBool::new(false));
    let later = Arc::new(AtomicBool::new(false));
    let (s, c) = (Arc::clone(&started), Arc::clone(&saw_cancel));
    exec(&r.reg, "spin", move |_, cx| {
        s.store(true, Ordering::SeqCst);
        let end = Instant::now() + Duration::from_secs(8);
        // Wait for the stop signal (bounded, so a broken stop fails the test instead of hanging it).
        while !cx.cancel.is_cancelled() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(1));
        }
        c.store(cx.cancel.is_cancelled(), Ordering::SeqCst);
        StepReport::done()
    });
    let l = Arc::clone(&later);
    exec(&r.reg, "later", move |_, _| {
        l.store(true, Ordering::SeqCst);
        StepReport::done()
    });
    let id = r.add(&["spin", "later"]);
    r.wait("the step to start", |_| started.load(Ordering::SeqCst));
    r.run("tasks.stop", json!({ "task": id })).unwrap();
    // The state shows Stopping at once; the step then ends and the task is Stopped.
    assert_eq!(r.of(id), TaskState::Stopping);
    r.wait("Stopped", |r| r.of(id) == TaskState::Stopped);
    assert!(saw_cancel.load(Ordering::SeqCst));
    assert!(!later.load(Ordering::SeqCst));
    assert_eq!(*r.completed.lock().unwrap(), [(id, false)]);
}

/// Covers: [F-TASK-03] [FS-07-04]
#[test]
fn kernel_stop_all_via_the_job_handler_command_stops_queued_and_running() {
    let mut r = rig();
    let started = Arc::new(AtomicBool::new(false));
    let s = Arc::clone(&started);
    // A step that spins until it is cancelled.
    exec(&r.reg, "spin", move |_, cx| {
        s.store(true, Ordering::SeqCst);
        let end = Instant::now() + Duration::from_secs(8);
        // Bounded, so a lost cancel cannot hang the suite.
        while !cx.cancel.is_cancelled() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(1));
        }
        StepReport::done()
    });
    // One slot: the second task queues behind the first.
    r.run("tasks.configure", json!({ "uploadLimit": 1 })).unwrap();
    let a = r.add(&["spin"]);
    let b = r.add(&["spin"]);
    r.wait("start", |_| started.load(Ordering::SeqCst));
    // The job handler's command stops both.
    r.run("tasks.stop_all", Value::Null).unwrap();
    r.wait("both stopped", |r| {
        r.of(a) == TaskState::Stopped && r.of(b) == TaskState::Stopped
    });
    // The StopUploads job is wired to the same command.
    let handler = r.k.dispatcher().registry().handler_for(JobKind::StopUploads);
    assert_eq!(handler, Some("tasks.stop_all"));
}

/// Covers: [F-TASK-02] [FS-07-02]
#[test]
fn kernel_upload_limit_caps_concurrent_steps() {
    // Limits 1 and 2 against four tasks.
    for limit in [1usize, 2] {
        let mut r = rig();
        let (now, peak) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let (n, p) = (Arc::clone(&now), Arc::clone(&peak));
        // The step counts how many run at once.
        exec(&r.reg, "slow", move |_, _| {
            let cur = n.fetch_add(1, Ordering::SeqCst) + 1;
            p.fetch_max(cur, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(15));
            n.fetch_sub(1, Ordering::SeqCst);
            StepReport::done()
        });
        r.run("tasks.configure", json!({ "uploadLimit": limit })).unwrap();
        let ids: Vec<u64> = (0..4).map(|_| r.add(&["slow"])).collect();
        r.k.settle().unwrap();
        // The peak never passes the limit, and all finish.
        assert!(peak.load(Ordering::SeqCst) <= limit, "limit {limit}");
        assert!(ids.iter().all(|id| r.of(*id) == TaskState::Completed));
    }
}

/// Covers: [F-TASK-01] [FS-07-01]
#[test]
fn kernel_interaction_pauses_until_a_valid_answer() {
    let mut r = rig();
    // The step asks first, then accepts the yes.
    exec(&r.reg, "ask", |_, cx| match cx.answer {
        None => StepReport::new(Outcome::Await(AwaitKind::Confirm)),
        Some(Decision::Accept) => StepReport::done(),
        Some(_) => StepReport::fail("unexpected"),
    });
    let id = r.add(&["ask"]);
    r.wait("the question", |r| {
        r.of(id) == TaskState::AwaitingUser(AwaitKind::Confirm)
    });
    // A path does not answer a yes/no question; the task keeps waiting.
    let bad = r.k.dispatch_as(
        Origin::Ui,
        "tasks.answer",
        json!({ "task": id, "decision": { "path": "/x" } }),
    );
    assert!(matches!(bad, Err(CommandError::InvalidParams(_))));
    assert_eq!(r.of(id), TaskState::AwaitingUser(AwaitKind::Confirm));
    r.k.dispatch_as(
        Origin::Ui,
        "tasks.answer",
        json!({ "task": id, "decision": "accept" }),
    )
    .unwrap();
    r.k.settle().unwrap();
    assert_eq!(r.of(id), TaskState::Completed);
    // Answering a finished task is refused.
    let late = r.k.dispatch_as(
        Origin::Ui,
        "tasks.answer",
        json!({ "task": id, "decision": "accept" }),
    );
    assert!(matches!(late, Err(CommandError::Disabled(_))));
}

/// Covers: [F-TASK-01] [FS-07-03]
#[test]
fn kernel_completed_task_enqueues_history_record_itself() {
    let mut r = rig();
    // One step uploads, one fails.
    exec(&r.reg, "upload-ok", |_, _| {
        let mut rep = StepReport::done();
        rep.patch.url = Some("https://x/a.png".to_owned());
        rep.patch.file_name = Some("shot.png".to_owned());
        rep.patch.file_path = Some("/s/shot.png".to_owned());
        rep
    });
    exec(&r.reg, "fails", |_, _| StepReport::fail("no"));
    // History is on, so a completion is recorded.
    r.run("tasks.configure", json!({ "historySaveTasks": true }))
        .unwrap();
    let ok = r.add(&["upload-ok"]);
    let bad = r.add(&["fails"]);
    r.k.settle().unwrap();
    // Only the first completes.
    assert_eq!(
        (r.of(ok), r.of(bad)),
        (TaskState::Completed, TaskState::Failed(FailKind::Step))
    );
    // One request, for the completed task only, in the shape `history.record` takes.
    let rec = r.recorded();
    assert_eq!(rec.history.len(), 1);
    let p = &rec.history[0];
    // The fields the history record carries.
    assert_eq!(p["fileName"], "shot.png");
    assert_eq!(p["filePath"], "/s/shot.png");
    assert_eq!(p["dataType"], "image");
    assert_eq!(p["dateTime"], "2023-11-14T22:13:20");
    assert_eq!(p["url"], "https://x/a.png");
    assert_eq!(
        p["completion"],
        json!({ "hasResult": true, "historySaveTasks": true, "historyCheckUrl": false, "hasUrl": true })
    );
}

/// Covers: [F-TASK-01] [FS-07-03]
#[test]
fn kernel_recovered_file_task_asks_recovery_cleanup_with_the_kept_copy() {
    let mut r = rig();
    r.reg
        .register_planner(
            "file-task",
            Arc::new(|input: &Value| {
                // The planner sees the plan input and builds the steps now.
                vec![StepSpec {
                    kind: input["step"].as_str().unwrap_or("copy").to_owned(),
                    args: Value::Null,
                }]
            }),
        )
        .unwrap();
    exec(&r.reg, "copy", |_, _| {
        let mut rep = StepReport::done();
        rep.patch.file_path = Some("/out/x.png".to_owned());
        rep
    });
    r.run(
        "tasks.start_file",
        json!({ "path": "/rec/x.png", "recovered": true }),
    )
    .unwrap();
    r.k.settle().unwrap();
    let rec = r.recorded();
    assert_eq!(
        rec.cleanup,
        [json!({ "name": "x.png", "ok": true, "kept": "/out/x.png" })]
    );
    // An empty path is refused.
    assert!(matches!(
        r.run("tasks.start_file", json!({ "path": "" })),
        Err(CommandError::InvalidParams(_))
    ));
}

/// Covers: [F-TASK-01] [FS-07-03]
#[test]
fn kernel_persists_a_volatile_capture_before_upload_and_keeps_the_recovery_file_on_failure() {
    let mut r = rig();
    let log = Arc::new(Mutex::new(Vec::new()));
    r.reg
        .register_planner("image-task", Arc::new(|_: &Value| vec![StepSpec::new("upload")]))
        .unwrap();
    let l = Arc::clone(&log);
    exec(&r.reg, "persist-recovery", move |s, _| {
        l.lock().unwrap().push(s.kind.clone());
        let mut rep = StepReport::done();
        rep.patch.persisted = Some(true);
        rep.patch.recovery_name = Some("r.png".to_owned());
        rep
    });
    let l = Arc::clone(&log);
    exec(&r.reg, "upload", move |s, _| {
        l.lock().unwrap().push(s.kind.clone());
        StepReport::fail("network down")
    });
    // A capture announces itself with its own task id; the feature starts the task.
    r.run("probe.capture", json!({ "task": 7 })).unwrap();
    r.k.settle().unwrap();
    assert_eq!(*log.lock().unwrap(), ["persist-recovery", "upload"]);
    assert_eq!(r.of(7), TaskState::Failed(FailKind::Step));
    // The failed upload leaves the recovery file: cleanup is told ok=false and nothing was kept.
    assert_eq!(
        r.recorded().cleanup,
        [json!({ "name": "r.png", "ok": false, "kept": null })]
    );
}

/// Covers: [F-TASK-01]
#[test]
fn kernel_upload_never_runs_when_nothing_can_persist_the_capture() {
    let mut r = rig();
    let ran = Arc::new(AtomicBool::new(false));
    r.reg
        .register_planner("image-task", Arc::new(|_: &Value| vec![StepSpec::new("upload")]))
        .unwrap();
    let flag = Arc::clone(&ran);
    exec(&r.reg, "upload", move |_, _| {
        flag.store(true, Ordering::SeqCst);
        StepReport::done()
    });
    r.run("probe.capture", json!({ "task": 3 })).unwrap();
    r.k.settle().unwrap();
    // No persist executor exists: the task fails visibly and the risky step never runs.
    assert_eq!(r.of(3), TaskState::Failed(FailKind::MissingExecutor));
    assert!(!ran.load(Ordering::SeqCst));
}

/// Covers: [F-TASK-01]
#[test]
fn kernel_duplicate_capture_id_is_refused_and_start_without_a_planner_fails_the_task() {
    let mut r = rig();
    r.run("probe.capture", json!({ "task": 5 })).unwrap();
    r.k.settle().unwrap();
    // No planner registered: the task failed, and it is not lost from the list.
    assert_eq!(r.of(5), TaskState::Failed(FailKind::MissingPlanner));
    // Starting the same id again is refused.
    let dup = r.run("tasks.start_image", json!({ "task": 5, "blob": 1 }));
    assert!(matches!(dup, Err(CommandError::InvalidParams(_))));
    assert_eq!(r.state().queue.records.len(), 1);
}

/// Covers: [F-TASK-03] [FS-07-10]
#[test]
fn kernel_retry_remove_and_clear() {
    let mut r = rig();
    let calls = Arc::new(AtomicUsize::new(0));
    let c = Arc::clone(&calls);
    exec(&r.reg, "flaky", move |_, _| {
        // The first call fails, later ones succeed.
        if c.fetch_add(1, Ordering::SeqCst) == 0 {
            StepReport::fail("first")
        } else {
            StepReport::done()
        }
    });
    let id = r.add(&["flaky"]);
    r.k.settle().unwrap();
    assert_eq!(r.of(id), TaskState::Failed(FailKind::Step));
    r.run("tasks.retry", json!({ "task": id })).unwrap();
    r.k.settle().unwrap();
    assert_eq!(r.of(id), TaskState::Completed);
    // A completed task does not retry.
    assert!(matches!(
        r.run("tasks.retry", json!({ "task": id })),
        Err(CommandError::Disabled(_))
    ));
    // Unknown ids are refused everywhere.
    assert!(matches!(
        r.run("tasks.stop", json!({ "task": 999 })),
        Err(CommandError::InvalidParams(_))
    ));
    let other = r.add(&["flaky"]);
    r.run("tasks.remove", json!({ "task": other })).unwrap();
    assert_eq!(*r.removed.lock().unwrap(), [other]);
    r.k.settle().unwrap();
    r.run("tasks.clear", Value::Null).unwrap();
    assert!(r.state().queue.records.is_empty());
    // Clearing an empty queue is fine.
    r.run("tasks.clear", Value::Null).unwrap();
}

/// Covers: [F-TASK-02] [FS-07-02]
#[test]
fn kernel_concurrent_enqueue_from_threads_loses_no_task() {
    let mut r = rig();
    exec(&r.reg, "a", |_, _| StepReport::done());
    let sender = r.k.dispatcher().runtime().unwrap().sender();
    // Eight threads post tasks at once.
    let handles: Vec<_> = (0..8)
        .map(|_| {
            let tx = sender.clone();
            std::thread::spawn(move || {
                // Each thread posts ten tasks to the inbox.
                for _ in 0..10 {
                    tx.post(InboxItem {
                        request: CommandRequest {
                            id: "tasks.add".into(),
                            params: json!({ "plan": { "fixed": [{ "kind": "a" }] } }),
                        },
                        origin: Origin::Control,
                        stamp: None,
                    });
                }
            })
        })
        .collect();
    // Wait for every poster.
    for h in handles {
        h.join().unwrap();
    }
    r.wait("80 tasks", |r| {
        let s = r.state();
        s.queue.records.len() == 80 && s.queue.records.iter().all(|t| t.state == TaskState::Completed)
    });
    // Ids are unique and the invariants hold.
    let mut ids: Vec<u64> = r.state().queue.records.iter().map(|t| t.id.0).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 80);
    r.state().queue.check_invariants().unwrap();
}

/// Covers: [F-TASK-25] [F-TASK-26] [F-TASK-27] [FS-16-05]
#[test]
fn kernel_actions_open_copy_and_delete() {
    let mut r = rig();
    exec(&r.reg, "result", |_, _| {
        let mut rep = StepReport::done();
        rep.patch.url = Some("https://x/a.png".to_owned());
        rep.patch.shortened_url = Some("https://s/1".to_owned());
        rep.patch.thumbnail_url = Some("https://x/t.png".to_owned());
        rep.patch.file_path = Some("/s/a.png".to_owned());
        rep
    });
    exec(&r.reg, "url-only", |_, _| {
        let mut rep = StepReport::done();
        rep.patch.url = Some("https://x/2".to_owned());
        rep
    });
    r.fs.write_atomic(std::path::Path::new("/s/a.png"), b"x", false)
        .unwrap();
    let a = r.add(&["result"]);
    let b = r.add(&["url-only"]);
    r.k.settle().unwrap();
    let act = |r: &mut Rig, action: &str, ids: Vec<u64>, confirmed: bool| -> Value {
        let out =
            r.k.dispatch_as(
                Origin::Ui,
                "tasks.action",
                json!({ "action": action, "ids": ids, "confirmed": confirmed }),
            )
            .unwrap()
            .output;
        r.k.settle().unwrap();
        out
    };
    // Open: URL, file, folder; the default open prefers the short URL.
    act(&mut r, "open-url", vec![a], false);
    act(&mut r, "open-file", vec![a], false);
    act(&mut r, "open-folder", vec![a], false);
    act(&mut r, "open-default", vec![a], false);
    assert_eq!(
        r.launcher.calls(),
        [
            LaunchCall::Url("https://x/a.png".into()),
            LaunchCall::Path("/s/a.png".into()),
            LaunchCall::Reveal("/s/a.png".into()),
            LaunchCall::Url("https://s/1".into()),
        ]
    );
    // Copy joins the selected URLs by CRLF; a task without the value is skipped.
    assert_eq!(act(&mut r, "copy-url", vec![a, b], false)["done"], true);
    assert_eq!(
        r.k.platform().clipboard.read_text().unwrap().unwrap(),
        "https://x/a.png\r\nhttps://x/2"
    );
    // Link formats use the original patterns; an image format needs an image URL.
    act(&mut r, "copy-html-linked-image", vec![a], false);
    assert_eq!(
        r.k.platform().clipboard.read_text().unwrap().unwrap(),
        "<a href=\"https://x/a.png\"><img src=\"https://x/t.png\"></a>"
    );
    act(&mut r, "copy-markdown-image", vec![a], false);
    assert_eq!(
        r.k.platform().clipboard.read_text().unwrap().unwrap(),
        "![](https://x/a.png)"
    );
    assert_eq!(
        act(&mut r, "copy-html-image", vec![b], false)["reason"],
        "not-applicable"
    );
    act(&mut r, "copy-file-name", vec![a], false);
    assert_eq!(r.k.platform().clipboard.read_text().unwrap().unwrap(), "a");
    act(&mut r, "copy-folder", vec![a], false);
    assert_eq!(r.k.platform().clipboard.read_text().unwrap().unwrap(), "/s");
    // Delete asks first: no keeps the file, yes removes it.
    assert_eq!(act(&mut r, "delete-file", vec![a], false)["reason"], "cancelled");
    assert!(r.fs.exists(std::path::Path::new("/s/a.png")));
    assert_eq!(act(&mut r, "delete-file", vec![a], true)["done"], true);
    assert!(!r.fs.exists(std::path::Path::new("/s/a.png")));
    // Unknown task, later-card actions, and clear.
    assert_eq!(
        act(&mut r, "copy-url", vec![999], false)["reason"],
        "unknown-task"
    );
    assert_eq!(
        act(&mut r, "upload", vec![a], false)["reason"],
        "not-available-yet"
    );
    assert_eq!(act(&mut r, "delete-item", vec![b], false)["done"], true);
    assert!(r.state().queue.get(TaskId(b)).is_none());
    act(&mut r, "clear", vec![], false);
    assert!(r.state().queue.records.is_empty());
}

/// Covers: [F-TASK-27] [S-DEST-05]
/// Ports: `$TS` `task-actions-service.test.ts` "opens the response window of the task" and `response-window.tsx` (`onOpenResponseUrl`
/// opens the URL the response came from, not the task's result URL)
#[test]
fn kernel_show_response_opens_the_window_of_the_task_and_open_response_url_opens_the_address_it_answered_from()
 {
    let mut r = rig();
    // One task whose destination answered (status, address, headers), one that has no response at all
    exec(&r.reg, "answered", |_, _| {
        let mut rep = StepReport::done();
        rep.patch.url = Some("https://x/a.png".to_owned());
        rep.patch.response_status = Some(200);
        rep.patch.response_url = Some("https://api.example/upload".to_owned());
        rep.patch.response_headers = vec![("content-type".to_owned(), "application/json".to_owned())];
        rep
    });
    exec(&r.reg, "bare", |_, _| StepReport::done());
    let answered = r.add(&["answered"]);
    let bare = r.add(&["bare"]);
    r.k.settle().unwrap();
    let act = |r: &mut Rig, action: &str, id: u64| -> Value {
        let out =
            r.k.dispatch_as(
                Origin::Ui,
                "tasks.action",
                json!({ "action": action, "ids": [id] }),
            )
            .unwrap()
            .output;
        r.k.settle().unwrap();
        out
    };
    // 1. The patch reached the task
    let record = r.state().queue.get(TaskId(answered)).unwrap().clone();
    assert_eq!(
        (
            record.result.response_status,
            record.result.response_url.as_deref(),
            record.result.response_headers.len()
        ),
        (Some(200), Some("https://api.example/upload"), 1)
    );
    // 2. Show response opens the window for the task, also for a task that has no response (the window says so)
    assert_eq!(act(&mut r, "show-response", answered)["done"], true);
    assert_eq!(r.state().ui.response_task, Some(answered));
    assert_eq!(act(&mut r, "show-response", bare)["done"], true);
    assert_eq!(r.state().ui.response_task, Some(bare));
    // 3. Open response URL goes to the OS with the address the response came from; a task without one opens nothing
    assert_eq!(act(&mut r, "open-response-url", answered)["done"], true);
    assert_eq!(act(&mut r, "open-response-url", bare)["reason"], "not-applicable");
    assert_eq!(
        r.launcher.calls(),
        [LaunchCall::Url("https://api.example/upload".into())]
    );
}

/// Covers: [F-TASK-26]
/// Ports: `$TS` `task-actions-service.ts` `copy-image-dimensions`: "width x height" of the picture file
#[test]
fn kernel_copy_image_dimensions_puts_width_x_height_of_the_picture_on_the_clipboard() {
    let mut r = rig();
    // A 3 x 2 picture and a task that wrote it; a second task with no file at all
    let picture = sx_raster::RgbaImage::new(3, 2, vec![255; 3 * 2 * 4]).unwrap();
    let png = sx_codecs::encode_png(&picture, &sx_codecs::PngOptions::default())
        .unwrap()
        .bytes
        .unwrap();
    exec(&r.reg, "picture", |_, _| {
        let mut rep = StepReport::done();
        rep.patch.file_path = Some("/s/p.png".to_owned());
        rep
    });
    exec(&r.reg, "no-file", |_, _| StepReport::done());
    r.fs.write_atomic(std::path::Path::new("/s/p.png"), &png, false)
        .unwrap();
    let with_file = r.add(&["picture"]);
    let without_file = r.add(&["no-file"]);
    r.k.settle().unwrap();
    let act = |r: &mut Rig, id: u64| -> Value {
        let out =
            r.k.dispatch_as(
                Origin::Ui,
                "tasks.action",
                json!({ "action": "copy-image-dimensions", "ids": [id], "confirmed": false }),
            )
            .unwrap()
            .output;
        r.k.settle().unwrap();
        out
    };
    // The picture's size, width first
    assert_eq!(act(&mut r, with_file)["done"], true);
    assert_eq!(r.k.platform().clipboard.read_text().unwrap().unwrap(), "3 x 2");
    // A task without a file has no picture: nothing is copied and the answer says why
    r.k.platform().clipboard.write_text("kept").unwrap();
    assert_eq!(act(&mut r, without_file)["reason"], "not-applicable");
    assert_eq!(r.k.platform().clipboard.read_text().unwrap().unwrap(), "kept");
}

/// Covers: [F-TASK-25] [FS-16-04]
/// Ports: `$TS` `task-actions-service.ts` thumbnail click `OpenURL`: "the result text, shortened URL else URL"
#[test]
fn kernel_open_result_url_opens_the_short_link_else_the_link_and_nothing_without_one() {
    let mut r = rig();
    // A task with both links, one with the link only, one with neither
    exec(&r.reg, "both", |_, _| {
        let mut rep = StepReport::done();
        rep.patch.url = Some("https://x/a.png".to_owned());
        rep.patch.shortened_url = Some("https://s/1".to_owned());
        rep
    });
    exec(&r.reg, "url-only", |_, _| {
        let mut rep = StepReport::done();
        rep.patch.url = Some("https://x/2".to_owned());
        rep
    });
    exec(&r.reg, "no-link", |_, _| StepReport::done());
    let both = r.add(&["both"]);
    let url_only = r.add(&["url-only"]);
    let no_link = r.add(&["no-link"]);
    r.k.settle().unwrap();
    let act = |r: &mut Rig, id: u64| -> Value {
        let out =
            r.k.dispatch_as(
                Origin::Ui,
                "tasks.action",
                json!({ "action": "open-result-url", "ids": [id], "confirmed": false }),
            )
            .unwrap()
            .output;
        r.k.settle().unwrap();
        out
    };
    // The short link wins, the link is the fallback
    act(&mut r, both);
    act(&mut r, url_only);
    // Without a link nothing opens and the answer says why
    assert_eq!(act(&mut r, no_link)["reason"], "not-applicable");
    assert_eq!(
        r.launcher.calls(),
        [
            LaunchCall::Url("https://s/1".into()),
            LaunchCall::Url("https://x/2".into()),
        ]
    );
}

/// Covers: [F-TASK-24] [FS-16-01]
/// Ports: `$TS` `index.ts` `deleteFile`: the toast's file is removed once the host has asked the user
#[test]
fn kernel_toast_delete_file_removes_the_file_of_the_toast_and_refuses_a_toast_without_one() {
    let mut r = rig();
    r.fs.write_atomic(std::path::Path::new("/s/a.png"), b"x", false)
        .unwrap();
    r.fs.write_atomic(std::path::Path::new("/s/keep.png"), b"y", false)
        .unwrap();
    // A toast with no file has nothing to delete: the call is refused and every file stays
    let refused = r.k.dispatch_as(
        Origin::Ui,
        "toast.delete_file",
        json!({ "url": "https://x/a.png" }),
    );
    assert!(
        matches!(refused, Err(CommandError::InvalidParams(_))),
        "{refused:?}"
    );
    r.k.settle().unwrap();
    assert!(r.fs.exists(std::path::Path::new("/s/a.png")));
    // The toast's file goes, and only that one
    r.k.dispatch_as(
        Origin::Ui,
        "toast.delete_file",
        json!({ "filePath": "/s/a.png", "url": null }),
    )
    .unwrap();
    r.k.settle().unwrap();
    assert!(!r.fs.exists(std::path::Path::new("/s/a.png")));
    assert!(r.fs.exists(std::path::Path::new("/s/keep.png")));
}

/// Covers: [F-TASK-25] [FS-16-05]
#[test]
fn kernel_show_errors_returns_the_error_text() {
    let mut r = rig();
    // A step that completes with two soft errors.
    exec(&r.reg, "two-errors", |_, _| {
        let mut rep = StepReport::done();
        rep.errors = vec!["error 1".to_owned(), "error 2".to_owned()];
        rep
    });
    let id = r.add(&["two-errors"]);
    r.k.settle().unwrap();
    // The action returns them joined by a blank line.
    let out =
        r.k.dispatch_as(
            Origin::Ui,
            "tasks.action",
            json!({ "action": "show-errors", "ids": [id] }),
        )
        .unwrap()
        .output;
    assert_eq!(out["text"], "error 1\n\nerror 2");
}

/// Covers: [F-TASK-05] [RF-16]
#[test]
fn kernel_inspect_view_shows_counters_and_no_user_content() {
    let mut r = rig();
    // A step whose result URL is user content.
    exec(&r.reg, "res", |_, _| {
        let mut rep = StepReport::done();
        rep.patch.url = Some("https://secret.example/abc".to_owned());
        rep
    });
    r.add(&["res"]);
    r.k.settle().unwrap();
    // The inspect view carries counters, never the content.
    let json = serde_json::to_string(&r.state()).unwrap();
    assert!(!json.contains("a.png") && !json.contains("secret"));
    assert!(json.contains("\"total\":1"));
    assert!(r.finished.lock().unwrap().iter().all(|f| f.status == "Completed"));
}

/// Covers: [S-SHELL-11][F-UP-19] the `DragDropUpload` job asks for the drop window (`$TS` `index.ts:1146`, `openDropWindow`);
/// a close request takes the ask back. The job's own params (the job, its settings, no file) are not an error.
#[test]
fn the_drop_window_is_asked_for_by_the_job_and_taken_back_by_a_close() {
    let mut r = rig();
    assert!(!r.state().ui.drop_window);
    // The params `jobs.run` hands its handler
    r.run(
        "tasks.show_drop_window",
        json!({ "job": "DragDropUpload", "taskSettings": {}, "file": null, "workflow": null, "mainWindow": false }),
    )
    .unwrap();
    assert!(r.state().ui.drop_window);
    // Asking again keeps it asked for
    r.run("tasks.show_drop_window", json!({})).unwrap();
    assert!(r.state().ui.drop_window);
    // The window's Esc
    r.run("tasks.show_drop_window", json!({ "open": false })).unwrap();
    assert!(!r.state().ui.drop_window);
    // Invalid input: a flag that is no flag is refused and changes nothing
    assert!(r.run("tasks.show_drop_window", json!({ "open": "yes" })).is_err());
    assert!(!r.state().ui.drop_window);
}

/// Covers: [F-TASK-24] owner review 2026-12-28 #14: an action that cannot work on the task (its file is gone, or it has none) says so;
/// one that works, or that the user gave up, does not
#[test]
fn an_action_that_does_not_apply_tells_the_user() {
    let mut r = rig();
    exec(&r.reg, "no-file", |_, _| StepReport::done());
    let id = r.add(&["no-file"]);
    r.k.settle().unwrap();
    // The commands that one action queues
    let mut queued = |action: &str, confirmed: bool| -> Vec<String> {
        r.k.dispatch_as(
            Origin::Ui,
            "tasks.action",
            json!({ "action": action, "ids": [id], "confirmed": confirmed }),
        )
        .unwrap()
        .follow_ups
        .into_iter()
        .map(|f| f.id)
        .collect()
    };
    // Nothing to work on: the file is missing
    for action in ["edit-image", "copy-image-dimensions", "pin", "delete-file"] {
        assert_eq!(queued(action, true), ["notifications.show_tip"], "{action}");
    }
    // The question was answered with No
    assert!(queued("delete-file", false).is_empty());
}
