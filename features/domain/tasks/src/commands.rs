//! Commands of the tasks feature (architect §7.1) and the driver that turns queue output into jobs, events and
//! effects.

use crate::actions;
use crate::completion::iso_local;
use crate::model::{Decision, FailKind, NewTask, Outcome, Plan, StepReport, TaskRecord, TaskState};
use crate::queue::{Out, PlanFn, Queue, QueueError};
use crate::registry::StepCx;
use crate::state::{
    QueueIdle, TaskAdded, TaskFinished, TaskProgress, TaskRemoved, TaskStatusChanged, TasksDeps, TasksEnv,
    TasksState,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;
use sx_contracts::cancel::{Cancel, CancelSource, CancelToken};
use sx_contracts::events::tasks::TaskCompleted;
use sx_contracts::ids::TaskId;
use sx_contracts::origin::Origin;
use sx_contracts::shared::task_list::{TaskList, TaskPhase, TaskRow};
use sx_kernel::effects::Effect;
use sx_kernel::jobs::JobSpec;
use sx_kernel::message::message;
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx, InstallError, Installer};

/// Planner name of an image task (registered by the pipeline feature, R4-07).
pub const PLAN_IMAGE: &str = "image-task";
/// Planner name of a file task (registered by the pipeline feature, R4-07).
pub const PLAN_FILE: &str = "file-task";

/// Every origin; the start commands are also reactions to capture events.
const ANY: &[Origin] = &Origin::ALL;

/// Metadata of a command anyone, events included, may run.
pub(crate) fn meta_any(label: &'static str) -> CommandMeta {
    CommandMeta {
        origins: ANY,
        reaction_safe: true,
        ..CommandMeta::new(label)
    }
}

/// Metadata of a command any origin but events may run.
pub(crate) fn meta_ui(label: &'static str) -> CommandMeta {
    CommandMeta::new(label)
}

/// Metadata of the step completion, which only the job that ended sends.
fn meta_job(label: &'static str) -> CommandMeta {
    CommandMeta {
        origins: &[Origin::Job],
        ..CommandMeta::new(label)
    }
}

/// The platform pieces and handles.
fn deps(ctx: &Ctx) -> Result<Arc<TasksDeps>, CommandError> {
    Ok(Arc::clone(&ctx.read::<TasksEnv>()?.0))
}

/// Turns a queue refusal into a command error.
fn refuse(e: QueueError) -> CommandError {
    match e {
        QueueError::Unknown => CommandError::InvalidParams("unknown task".to_owned()),
        QueueError::Duplicate => CommandError::InvalidParams("task id already used".to_owned()),
        QueueError::BadAnswer => CommandError::InvalidParams("answer does not fit the question".to_owned()),
        // The task is in a state where the call does not apply: the control is greyed out.
        QueueError::NotAwaiting | QueueError::NotRetryable => {
            CommandError::Disabled(message("tasks.not_available"))
        }
    }
}

/// Runs a queue call on the state, then carries out what it returned.
fn run_queue(
    ctx: &mut Ctx,
    call: impl FnOnce(&mut Queue, &mut PlanFn, u64) -> Result<Vec<Out>, QueueError>,
) -> Result<(), CommandError> {
    let d = deps(ctx)?;
    let now = d.clock.now_ms();
    let registry = d.registry.clone();
    // Plans are evaluated by the registry, lazily, when a task starts.
    let outs = ctx
        .write::<TasksState, _>(|s| {
            let mut plan = |p: &Plan| registry.plan(p);
            call(&mut s.queue, &mut plan, now)
        })?
        .map_err(refuse)?;
    drive(ctx, &d, outs)
}

/// Both token sides count as a stop: the job's own and the task's.
struct Either<'a>(&'a CancelToken, &'a CancelToken);

impl Cancel for Either<'_> {
    fn is_cancelled(&self) -> bool {
        self.0.is_cancelled() || self.1.is_cancelled()
    }
}

/// The completion request of a step job.
fn step_done(task: TaskId, epoch: u64, report: &StepReport) -> CommandRequest {
    CommandRequest {
        id: "tasks.step_done".into(),
        params: json!({ "task": task.0, "epoch": epoch, "report": report }),
    }
}

/// Starts the job of one step.
fn start_step(ctx: &mut Ctx, d: &Arc<TasksDeps>, out: Out) {
    // Only a `Run` output starts a job.
    let Out::Run {
        task,
        epoch,
        step,
        answer,
        payload,
        file_path,
    } = out
    else {
        // Only run requests need a job.
        return;
    };
    // The step's executor decides the pool.
    let executor = d.registry.executor(&step.kind);
    let pool = executor.as_ref().map_or(sx_kernel::jobs::Pool::Io, |e| e.pool());
    // A fresh token per step run: a stop cancels exactly this run.
    let token = CancelToken::default();
    d.tokens().insert(task.0, token.clone());
    let panicked = StepReport::new(Outcome::Fail(FailKind::Panic, "tasks.step_panicked".to_owned()));
    ctx.request_job(JobSpec {
        pool,
        key: None,
        group: None,
        name: "tasks.step",
        run: Box::new(move |env| {
            // A kind nobody handles fails the task instead of hanging it.
            let report = match executor {
                Some(e) => {
                    let cancel = Either(env.cancel, &token);
                    let cx = StepCx {
                        task,
                        answer,
                        cancel: &cancel,
                        progress: env.progress,
                        payload: &payload,
                        file_path: file_path.as_deref(),
                    };
                    e.run(&step, &cx)
                }
                None => StepReport::new(Outcome::Fail(
                    FailKind::MissingExecutor,
                    crate::queue::MISSING_EXECUTOR_KEY.to_owned(),
                )),
            };
            step_done(task, epoch, &report)
        }),
        // A panicking executor still ends the step.
        failure: step_done(task, epoch, &panicked),
    });
}

/// The task row phase of a state.
fn phase(state: TaskState) -> TaskPhase {
    match state {
        TaskState::Queued => TaskPhase::Queued,
        TaskState::Completed => TaskPhase::Completed,
        TaskState::Failed(_) => TaskPhase::Failed,
        TaskState::Stopped => TaskPhase::Cancelled,
        // Everything in between is running, a pause included.
        TaskState::Preparing | TaskState::Working | TaskState::AwaitingUser(_) | TaskState::Stopping => {
            TaskPhase::Running
        }
    }
}

/// Announces a finished task and enqueues the recovery cleanup.
fn finish(ctx: &mut Ctx, d: &Arc<TasksDeps>, id: TaskId) -> Result<(), CommandError> {
    // A task removed in the same batch has nothing left to announce.
    let Some(rec) = ctx.read::<TasksState>()?.queue.get(id).cloned() else {
        return Ok(());
    };
    let ok = rec.state == TaskState::Completed;
    ctx.emit(TaskCompleted { task: id, ok });
    ctx.emit(TaskFinished {
        task: id,
        status: rec.state.name(),
        data_type: rec.data_type.clone(),
        file_name: rec.file_name.clone(),
        file_path: rec.file_path.clone(),
        url: rec.result.url.clone(),
        thumbnail_url: rec.result.thumbnail_url.clone(),
        deletion_url: rec.result.deletion_url.clone(),
        shortened_url: rec.result.shortened_url.clone(),
        host: rec.result.host.clone(),
        date_time: iso_local(d.clock.now_ms(), d.clock.utc_offset_minutes()),
    });
    // A recovered or persisted capture: the recovery file goes once a second copy exists.
    if let Some(name) = &rec.recovery_name {
        // The copy is the file the task left somewhere other than where it started.
        let kept = rec
            .file_path
            .clone()
            .filter(|p| Some(p) != rec.start_path.as_ref());
        ctx.enqueue(CommandRequest {
            id: "recovery.cleanup".into(),
            params: json!({ "name": name, "ok": ok, "kept": kept }),
        });
    }
    Ok(())
}

/// Carries out the queue's output and refreshes the slices.
fn drive(ctx: &mut Ctx, d: &Arc<TasksDeps>, outs: Vec<Out>) -> Result<(), CommandError> {
    // One queue output after the other, in order.
    for out in outs {
        // Each output kind has its own effect.
        match out {
            Out::Added(task) => ctx.emit(TaskAdded { task }),
            Out::Changed(task, state) => ctx.emit(TaskStatusChanged {
                task,
                status: state.name(),
            }),
            Out::Progress(task, percent) => ctx.emit(TaskProgress { task, percent }),
            Out::Removed(task) => {
                ctx.emit(TaskRemoved { task });
                // The stop token of a forgotten task goes with it.
                let d2 = Arc::clone(d);
                ctx.effect(Effect {
                    name: "tasks.release",
                    run: Box::new(move |_env| {
                        d2.tokens().remove(&task.0);
                        None
                    }),
                    failure: None,
                });
            }
            Out::Finished(task) => finish(ctx, d, task)?,
            Out::Idle => ctx.emit(QueueIdle),
            Out::Cancel(task) => {
                // Cancelling is a recorded effect: the running step sees its token flip.
                let d2 = Arc::clone(d);
                ctx.effect(Effect {
                    name: "tasks.cancel",
                    run: Box::new(move |_env| {
                        // Cancel the token while it still exists.
                        if let Some(token) = d2.tokens().get(&task.0) {
                            token.cancel();
                        }
                        None
                    }),
                    failure: None,
                });
            }
            run @ Out::Run { .. } => start_step(ctx, d, run),
        }
    }
    // Counters and the shared task list follow the queue.
    let (rows, total, active, limit) = {
        let q = &ctx.read::<TasksState>()?.queue;
        let rows: Vec<TaskRow> = q
            .records
            .iter()
            .map(|r| TaskRow {
                id: r.id,
                name: r.file_name.clone(),
                phase: phase(r.state),
                percent: r.progress,
            })
            .collect();
        (rows, q.records.len(), q.active_count(), q.limit)
    };
    ctx.write::<TaskList, _>(|l| l.rows = rows)?;
    ctx.write::<TasksState, _>(|s| {
        s.revision += 1;
        s.total = total;
        s.active = active;
        s.limit = limit;
    })
}

/// Registers one command type with its metadata.
macro_rules! command {
    ($ty:ident, $id:literal, $params:ty, $meta:expr, |$ctx:ident, $p:ident| $body:expr) => {
        #[doc = concat!("The `", $id, "` command.")]
        pub struct $ty;

        impl Command for $ty {
            const ID: &'static str = $id;
            type Params = $params;
            type Output = ();

            fn metadata() -> CommandMeta {
                $meta
            }

            fn run($ctx: &mut Ctx, $p: $params) -> Result<(), CommandError> {
                $body
            }
        }
    };
}

/// A task id parameter.
#[derive(Deserialize, Serialize)]
pub struct IdParams {
    /// The task.
    pub task: u64,
}

command!(Add, "tasks.add", NewTask, meta_any("cmd.tasks.add"), |ctx, p| {
    run_queue(ctx, |q, plan, now| q.add(p, plan, now))
});

/// Params of `tasks.start_image`.
#[derive(Deserialize, Serialize)]
pub struct StartImageParams {
    /// Id supplied by the capturer.
    #[serde(default)]
    pub task: Option<u64>,
    /// The blob holding the pixels.
    pub blob: u64,
    /// The after-capture flags of this run (bit mask); absent uses the global settings.
    #[serde(default, rename = "afterCapture")]
    pub after_capture: Option<u32>,
}

command!(
    StartImage,
    "tasks.start_image",
    StartImageParams,
    meta_any("cmd.tasks.start_image"),
    |ctx, p| {
        let blob = p.blob;
        let started = run_queue(ctx, |q, plan, now| {
            q.add(
                NewTask {
                    id: p.task,
                    job: String::new(),
                    data_type: "image".to_owned(),
                    file_name: String::new(),
                    plan: Plan::Named {
                        name: PLAN_IMAGE.to_owned(),
                        input: json!({ "blob": p.blob, "afterCapture": p.after_capture }),
                    },
                    file_path: None,
                    // The pixels live only in the blob store until a step persists them.
                    volatile: true,
                    recovery_name: None,
                    payload: json!({ "blob": p.blob }),
                },
                plan,
                now,
            )
        });
        // The pixels were copied into the pipeline when the capture event arrived: the blob is not needed any more.
        // An id that is not a blob (a task started by hand) has nothing to release.
        let _ = ctx.txn().blob_release(sx_contracts::ids::BlobId(blob));
        started
    }
);

/// Params of `tasks.start_file`.
#[derive(Deserialize, Serialize)]
pub struct StartFileParams {
    /// Id supplied by the capturer.
    #[serde(default)]
    pub task: Option<u64>,
    /// The file.
    pub path: String,
    /// The file is a recovered capture from the recovery folder.
    #[serde(default)]
    pub recovered: bool,
}

command!(
    StartFile,
    "tasks.start_file",
    StartFileParams,
    meta_any("cmd.tasks.start_file"),
    |ctx, p| {
        // An empty path cannot start anything.
        if p.path.is_empty() {
            return Err(CommandError::InvalidParams("path must not be empty".to_owned()));
        }
        let name = actions::base_name(&p.path).to_owned();
        run_queue(ctx, |q, plan, now| {
            q.add(
                NewTask {
                    id: p.task,
                    job: String::new(),
                    data_type: "file".to_owned(),
                    file_name: name.clone(),
                    plan: Plan::Named {
                        name: PLAN_FILE.to_owned(),
                        input: json!({ "path": p.path }),
                    },
                    file_path: Some(p.path.clone()),
                    volatile: false,
                    // A recovered file is cleaned up once the task finished with a second copy.
                    recovery_name: p.recovered.then_some(name),
                    payload: Value::Null,
                },
                plan,
                now,
            )
        })
    }
);

/// Params of `tasks.step_done`.
#[derive(Deserialize, Serialize)]
pub struct StepDoneParams {
    /// The task.
    pub task: u64,
    /// The run the report belongs to.
    pub epoch: u64,
    /// What the step reported.
    pub report: StepReport,
}

command!(
    StepDone,
    "tasks.step_done",
    StepDoneParams,
    meta_job("cmd.tasks.step_done"),
    |ctx, p| {
        run_queue(ctx, |q, plan, now| {
            Ok(q.step_done(TaskId(p.task), p.epoch, p.report, plan, now))
        })
    }
);

/// Params of `tasks.answer`.
#[derive(Deserialize, Serialize)]
pub struct AnswerParams {
    /// The task.
    pub task: u64,
    /// The answer.
    pub decision: Decision,
}

command!(
    Answer,
    "tasks.answer",
    AnswerParams,
    meta_ui("cmd.tasks.answer"),
    |ctx, p| {
        run_queue(ctx, |q, plan, now| {
            q.answer(TaskId(p.task), p.decision, plan, now)
        })
    }
);

command!(
    Stop,
    "tasks.stop",
    IdParams,
    meta_ui("cmd.tasks.stop"),
    |ctx, p| run_queue(ctx, |q, plan, now| q.stop(TaskId(p.task), plan, now))
);

command!(
    StopAll,
    "tasks.stop_all",
    Value,
    CommandMeta {
        origins: ANY,
        ..CommandMeta::new("cmd.tasks.stop_all")
    },
    |ctx, _p| run_queue(ctx, |q, plan, now| Ok(q.stop_all(plan, now)))
);

command!(
    Retry,
    "tasks.retry",
    IdParams,
    meta_ui("cmd.tasks.retry"),
    |ctx, p| run_queue(ctx, |q, plan, now| q.retry(TaskId(p.task), plan, now))
);

command!(
    Remove,
    "tasks.remove",
    IdParams,
    meta_ui("cmd.tasks.remove"),
    |ctx, p| run_queue(ctx, |q, plan, now| q.remove(TaskId(p.task), plan, now))
);

command!(
    Clear,
    "tasks.clear",
    Value,
    meta_ui("cmd.tasks.clear"),
    |ctx, _p| run_queue(ctx, |q, plan, now| Ok(q.clear(plan, now)))
);

/// Params of `tasks.progress`.
#[derive(Deserialize, Serialize)]
pub struct ProgressParams {
    /// The task.
    pub task: u64,
    /// Percent; above 100 is clamped.
    pub percent: u8,
}

command!(
    Progress,
    "tasks.progress",
    ProgressParams,
    meta_ui("cmd.tasks.progress"),
    |ctx, p| run_queue(ctx, |q, _plan, _now| q.progress(TaskId(p.task), p.percent))
);

/// Params of `tasks.configure`; a missing field keeps its value.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigureParams {
    /// Most uploads at once (0 = unlimited).
    #[serde(default)]
    pub upload_limit: Option<usize>,
    /// Save finished tasks into the history.
    #[serde(default)]
    pub history_save_tasks: Option<bool>,
    /// Save only tasks with a URL.
    #[serde(default)]
    pub history_check_url: Option<bool>,
}

command!(
    Configure,
    "tasks.configure",
    ConfigureParams,
    meta_ui("cmd.tasks.configure"),
    |ctx, p| {
        ctx.write::<TasksState, _>(|s| {
            // Each setting changes only when given.
            if let Some(v) = p.history_save_tasks {
                s.history_save_tasks = v;
            }
            if let Some(v) = p.history_check_url {
                s.history_check_url = v;
            }
        })?;
        // A new limit may start queued tasks right away.
        match p.upload_limit {
            Some(limit) => run_queue(ctx, |q, plan, now| Ok(q.set_limit(limit, plan, now))),
            None => run_queue(ctx, |_q, _plan, _now| Ok(Vec::new())),
        }
    }
);

/// Params of `tasks.action`.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionParams {
    /// Action id (`open-url`, `copy-url`, `delete-file`…).
    pub action: String,
    /// The selected tasks.
    #[serde(default)]
    pub ids: Vec<u64>,
    /// The user confirmed a destructive action.
    #[serde(default)]
    pub confirmed: bool,
}

/// What an action did.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct ActionOutput {
    /// The action ran.
    pub done: bool,
    /// Why it did not: `not-applicable`, `not-available-yet`, `cancelled` or `unknown-task`.
    pub reason: Option<String>,
    /// Text for the caller to show (errors).
    pub text: Option<String>,
}

impl ActionOutput {
    /// The action ran.
    fn ok() -> Self {
        Self {
            done: true,
            ..Self::default()
        }
    }

    /// The action did not run.
    fn no(reason: &str) -> Self {
        Self {
            reason: Some(reason.to_owned()),
            ..Self::default()
        }
    }
}

/// Sends text to the clipboard as a recorded effect.
fn copy_text(ctx: &mut Ctx, d: &Arc<TasksDeps>, text: String) {
    let d = Arc::clone(d);
    ctx.effect(Effect {
        name: "tasks.copy",
        run: Box::new(move |_env| {
            // A clipboard that refuses is a quiet no-op, as in the original.
            let _ = d.clipboard.write_text(&text);
            None
        }),
        failure: None,
    });
}

/// What a launch effect opens.
enum Launch {
    Url(String),
    Path(String),
    Reveal(String),
}

/// Hands a URL or path to the OS as a recorded effect.
fn launch(ctx: &mut Ctx, d: &Arc<TasksDeps>, what: Launch) {
    let d = Arc::clone(d);
    ctx.effect(Effect {
        name: "tasks.open",
        run: Box::new(move |_env| {
            // A failed launch is not retried.
            let _ = match &what {
                Launch::Url(u) => d.launcher.open_url(u),
                Launch::Path(p) => d.launcher.open_path(Path::new(p)),
                Launch::Reveal(p) => d.launcher.reveal(Path::new(p)),
            };
            None
        }),
        failure: None,
    });
}

/// A non-empty option.
fn some(v: &Option<String>) -> Option<String> {
    v.clone().filter(|s| !s.is_empty())
}

/// The action on the selected records, apart from the queue ones.
fn act(
    ctx: &mut Ctx,
    d: &Arc<TasksDeps>,
    action: &str,
    recs: &[TaskRecord],
    confirmed: bool,
) -> ActionOutput {
    // No task, no action.
    let Some(first) = recs.first() else {
        return ActionOutput::no("unknown-task");
    };
    // One text per selected task that has the value, joined by CRLF.
    let texts = |pick: &dyn Fn(&TaskRecord) -> Option<String>| -> Vec<String> {
        recs.iter().filter_map(pick).collect()
    };
    let copy = |ctx: &mut Ctx, items: Vec<String>| {
        // Nothing to copy is "not applicable".
        if items.is_empty() {
            return ActionOutput::no("not-applicable");
        }
        copy_text(ctx, d, actions::join_lines(&items));
        ActionOutput::ok()
    };
    // A launch needs something to open.
    let open = |ctx: &mut Ctx, what: Option<Launch>| match what {
        Some(w) => {
            launch(ctx, d, w);
            ActionOutput::ok()
        }
        None => ActionOutput::no("not-applicable"),
    };
    // One arm per action name.
    match action {
        "open-url" => open(ctx, some(&first.result.url).map(Launch::Url)),
        "open-shortened-url" => open(ctx, some(&first.result.shortened_url).map(Launch::Url)),
        "open-thumbnail-url" => open(ctx, some(&first.result.thumbnail_url).map(Launch::Url)),
        "open-deletion-url" => open(ctx, some(&first.result.deletion_url).map(Launch::Url)),
        "open-file" => open(ctx, some(&first.file_path).map(Launch::Path)),
        "open-thumbnail-file" => open(ctx, some(&first.result.thumbnail_path).map(Launch::Path)),
        "open-folder" => open(ctx, some(&first.file_path).map(Launch::Reveal)),
        // The default open prefers the short URL, then the URL, then the file.
        "open-default" => open(
            ctx,
            some(&first.result.shortened_url)
                .or_else(|| some(&first.result.url))
                .map(Launch::Url)
                .or_else(|| some(&first.file_path).map(Launch::Path)),
        ),
        "copy-url" => copy(ctx, texts(&|r| some(&r.result.url))),
        "copy-shortened-url" => copy(ctx, texts(&|r| some(&r.result.shortened_url))),
        "copy-thumbnail-url" => copy(ctx, texts(&|r| some(&r.result.thumbnail_url))),
        "copy-deletion-url" => copy(ctx, texts(&|r| some(&r.result.deletion_url))),
        "copy-file-path" => copy(ctx, texts(&|r| some(&r.file_path))),
        "copy-file-name" => copy(
            ctx,
            texts(&|r| {
                some(&r.file_path).map(|p| actions::without_extension(actions::base_name(&p)).to_owned())
            }),
        ),
        "copy-file-name-ext" => copy(
            ctx,
            texts(&|r| some(&r.file_path).map(|p| actions::base_name(&p).to_owned())),
        ),
        "copy-folder" => copy(
            ctx,
            texts(&|r| some(&r.file_path).map(|p| actions::dir_name(&p).to_owned())),
        ),
        // Link formats of the original, one per format.
        a if a.starts_with("copy-html-")
            || a.starts_with("copy-forum-")
            || a.starts_with("copy-markdown-") =>
        {
            copy(ctx, texts(&|r| actions::link_text(a, r)))
        }
        "show-errors" => {
            // The caller shows the text; the errors of every selected task, blank line between.
            let text = recs
                .iter()
                .flat_map(|r| r.errors.iter().cloned())
                .collect::<Vec<_>>()
                .join("\n\n");
            ActionOutput {
                done: true,
                text: Some(text),
                ..ActionOutput::default()
            }
        }
        "delete-file" => {
            // A file is only deleted after the user said yes.
            if !confirmed {
                return ActionOutput::no("cancelled");
            }
            // A task without a file has nothing to delete.
            let Some(path) = some(&first.file_path) else {
                return ActionOutput::no("not-applicable");
            };
            let d = Arc::clone(d);
            ctx.effect(Effect {
                name: "tasks.delete_file",
                run: Box::new(move |_env| {
                    // A missing file is already what the user wants.
                    let _ = d.fs.delete(Path::new(&path));
                    None
                }),
                failure: None,
            });
            ActionOutput::ok()
        }
        // Upload, editors and the other actions belong to later cards.
        _ => ActionOutput::no("not-available-yet"),
    }
}

/// Runs an action on the selection.
pub struct Action;

impl Command for Action {
    const ID: &'static str = "tasks.action";
    type Params = ActionParams;
    type Output = ActionOutput;

    fn metadata() -> CommandMeta {
        meta_ui("cmd.tasks.action")
    }

    fn run(ctx: &mut Ctx, p: ActionParams) -> Result<ActionOutput, CommandError> {
        let d = deps(ctx)?;
        // The selected tasks that still exist.
        let recs: Vec<TaskRecord> = {
            let q = &ctx.read::<TasksState>()?.queue;
            p.ids
                .iter()
                .filter_map(|id| q.get(TaskId(*id)).cloned())
                .collect()
        };
        // Stop and delete take the selection; the rest is per action.
        match p.action.as_str() {
            // Clear works on no selection.
            "clear" => {
                run_queue(ctx, |q, plan, now| Ok(q.clear(plan, now)))?;
                Ok(ActionOutput::ok())
            }
            "stop" | "delete-item" => {
                // Without a task there is nothing to stop or remove.
                if recs.is_empty() {
                    return Ok(ActionOutput::no("unknown-task"));
                }
                // Each selected task in turn.
                for rec in &recs {
                    let id = rec.id;
                    // Stop keeps the record; delete forgets it.
                    if p.action == "stop" {
                        run_queue(ctx, |q, plan, now| q.stop(id, plan, now))?;
                    } else {
                        run_queue(ctx, |q, plan, now| q.remove(id, plan, now))?;
                    }
                }
                Ok(ActionOutput::ok())
            }
            other => Ok(act(ctx, &d, other, &recs, p.confirmed)),
        }
    }
}

/// Registers every command.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    // Creating tasks.
    ins.command::<Add>()?;
    ins.command::<StartImage>()?;
    ins.command::<StartFile>()?;
    // The step completion and the user's controls.
    ins.command::<StepDone>()?;
    ins.command::<Answer>()?;
    ins.command::<Stop>()?;
    ins.command::<StopAll>()?;
    ins.command::<Retry>()?;
    ins.command::<Remove>()?;
    ins.command::<Clear>()?;
    ins.command::<Progress>()?;
    ins.command::<Configure>()?;
    ins.command::<Action>()
}
