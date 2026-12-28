//! Commands of the tasks feature (architect §7.1) and the driver that turns queue output into jobs, events and
//! effects.

pub mod clipboard_text;
pub mod debug_test;
pub mod image_upload;
mod menu_actions;
pub mod thumbnail_click;

use crate::actions;
use crate::completion::iso_local;
use crate::model::{Decision, FailKind, NewTask, Outcome, Plan, StepReport, TaskRecord, TaskState};
use crate::queue::{Out, PlanFn, Queue, QueueError};
use crate::registry::StepCx;
use crate::state::{
    ClipboardSnapshot, Prompt, QueueIdle, TaskAdded, TaskFinished, TaskProgress, TaskRemoved,
    TaskStatusChanged, TasksDeps, TasksEnv, TasksState,
};
use clipboard_text::{ClipboardTextSettings, TextAction, text_action, wrap_custom_text};
use debug_test::{DebugTest, TEST_TEXT, TEST_URL};
use image_upload::{after_capture_of, processes_images};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use sx_contracts::cancel::{Cancel, CancelSource, CancelToken};
use sx_contracts::contrib::job_handler::JobHandler;
use sx_contracts::events::tasks::TaskCompleted;
use sx_contracts::ids::TaskId;
use sx_contracts::jobs::JobKind;
use sx_contracts::origin::Origin;
use sx_contracts::shared::task_list::{TaskList, TaskPhase, TaskRow};
use sx_kernel::effects::Effect;
use sx_kernel::jobs::JobSpec;
use sx_kernel::message::message;
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx, InstallError, Installer};
use sx_pipeline_plan::{DataType, data_type_by_extension};
use sx_raster::RgbaImage;

/// Planner name of an image task (registered by the pipeline feature, R4-07).
pub const PLAN_IMAGE: &str = "image-task";
/// Planner name of a file task (registered by the pipeline feature, R4-07).
pub const PLAN_FILE: &str = "file-task";
/// Planner name of a file the user asked to upload (the `FileUpload` job): the upload is its only step.
pub const PLAN_UPLOAD_FILE: &str = "upload-file-task";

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
pub(crate) fn deps(ctx: &Ctx) -> Result<Arc<TasksDeps>, CommandError> {
    Ok(Arc::clone(&ctx.read::<TasksEnv>()?.0))
}

/// The refusal of an upload without anything to upload; the user reads the text of `key`.
fn nothing_to_upload(key: &str) -> CommandError {
    CommandError::Failed {
        key: key.to_owned(),
        detail: String::new(),
    }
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
        persisted,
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
                        persisted,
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
            .map(|r| {
                // The grid draws a tile from the file and the result links of the task
                let mut row = TaskRow::new(r.id, r.file_name.clone(), phase(r.state), r.progress);
                row.data_type = r.data_type.clone();
                row.file_path = r.file_path.clone();
                row.thumbnail_path = r.result.thumbnail_path.clone();
                row.url = r.result.url.clone();
                row.short_url = r.result.shortened_url.clone();
                row.thumbnail_url = r.result.thumbnail_url.clone();
                row.deletion_url = r.result.deletion_url.clone();
                row.status_text = r.status_text.clone();
                row.error_count = r.errors.len();
                row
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
    /// The file is recovered from the recovery folder.
    #[serde(default)]
    pub recovered: bool,
    /// The user asked to upload this file (the `FileUpload` job), whatever the after-capture flags say.
    #[serde(default)]
    pub upload: bool,
    /// The kind of upload the caller decided (`text` for a generated index), instead of the one the extension lists give.
    #[serde(default, rename = "dataType")]
    pub data_type: Option<String>,
    /// The other files of the batch this file leads (more than ten files upload together, S-PIPE-06): the task asks
    /// about the whole batch first and starts the others when it is accepted.
    #[serde(default)]
    pub batch: Vec<String>,
    /// The file is a finished recording whose run asked for the after-capture window: the task opens it first, renames
    /// the file when the user typed a name and plans its work with the flags the user chose (flow 11 section 6).
    #[serde(default)]
    pub review: bool,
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
        // What the executors read of the task: the caller's data type and the rest of a batch (none: no payload)
        let mut payload = serde_json::Map::new();
        // The upload step reads the caller's data type from the payload (none: the extension lists decide)
        if let Some(data_type) = &p.data_type {
            payload.insert("dataType".to_owned(), json!(data_type));
        }
        // The batch's question reads the other files from the payload
        if !p.batch.is_empty() {
            payload.insert("batch".to_owned(), json!(p.batch));
        }
        // The after-capture window's step reads this to treat the task's file as a recording, not a picture
        if p.review {
            payload.insert("review".to_owned(), json!(true));
        }
        let payload = if payload.is_empty() {
            Value::Null
        } else {
            Value::Object(payload)
        };
        run_queue(ctx, |q, plan, now| {
            q.add(
                NewTask {
                    id: p.task,
                    job: String::new(),
                    data_type: "file".to_owned(),
                    file_name: name.clone(),
                    plan: Plan::Named {
                        // An uploaded file runs the upload alone; a captured file follows the flags
                        name: if p.upload { PLAN_UPLOAD_FILE } else { PLAN_FILE }.to_owned(),
                        // The planner puts the batch's question in front of the upload, and the window in front of all
                        input: json!({ "path": p.path, "batch": !p.batch.is_empty(), "review": p.review, "task": p.task }),
                    },
                    file_path: Some(p.path.clone()),
                    volatile: false,
                    // A recovered file is cleaned up once the task finished with a second copy.
                    recovery_name: p.recovered.then_some(name),
                    payload,
                },
                plan,
                now,
            )
        })
    }
);

/// What a job handler of the upload jobs receives from `jobs.run`.
#[derive(Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct UploadJobParams {
    /// The file, folder or URL the job works on.
    pub file: Option<String>,
    /// The effective task settings `jobs.run` resolved for the job (`UploadSettings.ClipboardUpload*` for the clipboard job).
    pub task_settings: Option<Value>,
    /// Started from the main window or tray Upload menu (the clipboard job has a variant that asks first).
    pub main_window: bool,
    /// The workflow that started the job (`jobs.run` passes it on); its settings then belong to the uploads it starts.
    pub workflow: Option<Value>,
}

/// Starts the upload of one file: a task whose only step is the upload. `batch` is the other files of the batch this file
/// leads (empty for a single file).
fn upload_file_request(path: &str, batch: &[String], task: Option<u64>) -> CommandRequest {
    CommandRequest {
        id: "tasks.start_file".into(),
        params: json!({ "path": path, "upload": true, "batch": batch, "task": task }),
    }
}

/// Takes a task id for a task whose pixels the pipeline holds before the task exists: the queue hands it to no other task.
fn reserve_task_id(ctx: &mut Ctx) -> Result<u64, CommandError> {
    ctx.write::<TasksState, _>(|s| {
        let id = s.queue.next_id;
        // Later tasks count on from here, so the reserved id stays free until the task is added with it
        s.queue.next_id = id.saturating_add(1);
        id
    })
}

/// Starts an image task on a picture the user asked to upload. With `process` (the job's task settings, when it asks for the
/// image pipeline) the picture runs the after-capture tasks of those settings like a capture does (original: `RunImageTask`;
/// `$TS` `runImageTask`); without it only the upload runs (encode, then upload). `payload` is what the steps read of the
/// task (`Null` for none).
pub(crate) fn start_picture_task(
    ctx: &mut Ctx,
    d: &TasksDeps,
    image: RgbaImage,
    (job, file_name): (&str, &str),
    process: Option<&Value>,
    payload: Value,
) -> Result<(), CommandError> {
    // The pixels go to the pipeline's slot under the task's id before the task exists
    let id = reserve_task_id(ctx)?;
    d.pipeline.put_image(TaskId(id), image);
    // The plan the task runs: the image pipeline when the job processes pictures, the upload alone otherwise
    let plan = match process {
        // The image pipeline: the flags of the job's settings choose its steps (none: the pipeline's own flags)
        Some(settings) => {
            let flags = after_capture_of(settings);
            // The run's flags also decide its completion (the copy of the URL, the toast), as a capture's do
            if let Some(bits) = flags {
                d.pipeline.put_flags(TaskId(id), bits);
            }
            json!({ "named": { "name": PLAN_IMAGE, "input": { "afterCapture": flags } } })
        }
        // Only the upload
        None => json!({ "fixed": [{ "kind": "encode", "args": null }, { "kind": "upload", "args": null }] }),
    };
    ctx.enqueue(CommandRequest {
        id: "tasks.add".into(),
        params: json!({
            "id": id, "job": job, "dataType": "image", "fileName": file_name, "volatile": true, "plan": plan,
            "payload": payload,
        }),
    });
    Ok(())
}

/// Starts the upload of one file. A picture runs the image pipeline instead when the job's task settings switch
/// `ProcessImagesDuringFileUpload` on (`$TS` `uploadFile`); a picture that cannot be read or decoded uploads as a plain file
/// (the original would end with no image). The leader of a batch (`batch`) asks its question first and uploads as it is.
fn upload_file(
    ctx: &mut Ctx,
    d: &TasksDeps,
    path: &str,
    batch: &[String],
    (task_settings, own): (Option<&Value>, bool),
) -> Result<(), CommandError> {
    // The extension lists of the upload settings say which files are pictures (the step's own default before they load)
    let lists = d
        .pipeline
        .upload_pipeline()
        .map(|up| up.settings())
        .unwrap_or_default();
    let picture =
        data_type_by_extension(path, &lists.image_extensions, &lists.text_extensions) == DataType::Image;
    // Only a picture the job asks to process, outside a batch that is still to be confirmed
    if let Some(settings) = task_settings.filter(|s| processes_images(s, "ProcessImagesDuringFileUpload"))
        && picture
        && batch.is_empty()
        // The picture is loaded with its orientation applied, like a captured blob
        && let Some(image) = d
            .fs
            .read(Path::new(path))
            .ok()
            .and_then(|bytes| sx_codecs::decode_image(&bytes, true).ok())
    {
        // The picture runs the image pipeline instead of the file upload
        return start_picture_task(
            ctx,
            d,
            image,
            ("", actions::base_name(path)),
            Some(settings),
            Value::Null,
        );
    }
    // A workflow's upload keeps the settings of the workflow (its destination, its after-upload tasks): the task is numbered first so
    // the pipeline can hold them under its id; any other upload follows the settings document
    let task = match task_settings.filter(|_| own) {
        Some(settings) => {
            let id = reserve_task_id(ctx)?;
            d.pipeline.put_task_settings(TaskId(id), settings);
            Some(id)
        }
        None => None,
    };
    ctx.enqueue(upload_file_request(path, batch, task));
    Ok(())
}

/// More files than this upload only after the user confirmed (the original's multi-upload warning: more than ten files).
const MULTI_UPLOAD_LIMIT: usize = 10;

/// Starts one upload task per file. A list of more than [`MULTI_UPLOAD_LIMIT`] files with `ShowMultiUploadWarning` on starts
/// only its first file, which carries the others and asks "Are you sure you want to upload {n} files?" before any upload
/// (S-PIPE-06); the answer starts the rest. Original: `UploadManager.UploadFile(string[])`; `$TS` `uploadFiles`.
fn upload_files(ctx: &mut Ctx, files: &[String], run: (Option<&Value>, bool)) -> Result<(), CommandError> {
    let d = deps(ctx)?;
    // The warning is on until the upload step reads the document's `ShowMultiUploadWarning`
    let warn = d
        .pipeline
        .upload_pipeline()
        .is_none_or(|up| up.settings().show_multi_upload_warning);
    // A long list with the warning on is led by its first file; any other list starts every file at once
    match files.split_first() {
        Some((first, rest)) if warn && files.len() > MULTI_UPLOAD_LIMIT => {
            upload_file(ctx, &d, first, rest, run)?;
        }
        _ => {
            // One task per file
            for file in files {
                upload_file(ctx, &d, file, &[], run)?;
            }
        }
    }
    Ok(())
}

command!(
    JobFile,
    "tasks.job_file",
    UploadJobParams,
    meta_any("cmd.tasks.job_file"),
    |ctx, p| {
        // A file the caller gives uploads as it is; a folder uploads every file below it (`$TS` `uploadFile`)
        if let Some(path) = p.file.filter(|f| !f.is_empty()) {
            let d = deps(ctx)?;
            // A path that cannot be read is no folder: the task reports it
            if d.fs.stat(Path::new(&path)).is_ok_and(|stat| stat.is_dir) {
                return upload_folder(ctx, &d, &path, (p.task_settings.as_ref(), p.workflow.is_some()));
            }
            return upload_file(
                ctx,
                &d,
                &path,
                &[],
                (p.task_settings.as_ref(), p.workflow.is_some()),
            );
        }
        // A call that is no job run (`jobs.run` always sends the job's settings) and names no file is the caller's mistake
        if p.task_settings.is_none() {
            return Err(CommandError::InvalidParams("no file to upload".to_owned()));
        }
        // A job run without a file asks with the original's file dialog (`UploadManager.UploadFile()`), which starts in the
        // folder of the last pick when that folder still exists
        // Ported: $TS upload-tasks-service.ts `uploadFilesFromDialog`
        let d = deps(ctx)?;
        let remembered = d
            .pipeline
            .upload_pipeline()
            .map(|up| up.settings().file_dialog_folder)
            .unwrap_or_default();
        let start = (!remembered.is_empty()
            && d.fs.stat(Path::new(&remembered)).is_ok_and(|stat| stat.is_dir))
        .then(|| std::path::PathBuf::from(remembered));
        let task_settings = p.task_settings;
        // The dialog runs as an effect so the engine is not held while it is open
        ctx.effect(Effect {
            name: "tasks.pick_files",
            run: Box::new(move |_env| {
                let options = sx_platform::dialogs::FileDialogOptions {
                    title: "ShareX - File upload".to_owned(),
                    directory: start,
                    extensions: Vec::new(),
                    file_name: None,
                };
                // A cancelled or failed dialog answers with no file, which starts nothing
                let files = d.dialogs.open_files(&options).unwrap_or_default();
                Some(CommandRequest {
                    id: "tasks.files_picked".into(),
                    params: json!({
                        "files": files.iter().map(|f| f.to_string_lossy().into_owned()).collect::<Vec<_>>(),
                        // The picked files upload under the settings of the job that asked for the dialog
                        "taskSettings": task_settings,
                    }),
                })
            }),
            failure: None,
        });
        Ok(())
    }
);

/// Params of `tasks.files_picked`.
#[derive(Deserialize, Serialize)]
pub struct FilesPickedParams {
    /// The files the dialog answered with; none when it was cancelled.
    pub files: Vec<String>,
    /// The task settings of the job that asked for the dialog; none uploads the files as they are.
    #[serde(default, rename = "taskSettings")]
    pub task_settings: Option<Value>,
}

command!(
    FilesPicked,
    "tasks.files_picked",
    FilesPickedParams,
    meta_job("cmd.tasks.files_picked"),
    |ctx, p| {
        // A cancelled dialog uploads nothing and keeps the remembered folder
        let Some(first) = p.files.first() else {
            return Ok(());
        };
        // The folder of the first file is where the dialog starts next time (`FileUploadDefaultDirectory`)
        if let Some(folder) = Path::new(first).parent() {
            ctx.enqueue(CommandRequest {
                id: "settings.set".into(),
                params: json!({
                    "section": "application",
                    "path": "FileUploadDefaultDirectory",
                    "value": folder.to_string_lossy(),
                }),
            });
        }
        // One upload task per file (more than ten ask first)
        // The files the dialog picked belong to the menu's job, not to a workflow
        upload_files(ctx, &p.files, (p.task_settings.as_ref(), false))
    }
);

/// Every file below `folder`, in name order (the original uploads each one on its own, without a zip).
fn files_below(d: &TasksDeps, folder: &Path) -> Vec<String> {
    let mut files = Vec::new();
    // Folders still to read; the stack makes the walk iterative
    let mut pending = vec![folder.to_path_buf()];
    // Walk the folder tree without recursion
    while let Some(dir) = pending.pop() {
        // An unreadable folder contributes nothing
        let Ok(mut entries) = d.fs.list(&dir) else {
            continue;
        };
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        // Sub-folders are walked later, files are taken now
        for entry in entries {
            let path = dir.join(&entry.name);
            // A subfolder is queued, a file is collected
            if entry.is_dir {
                pending.push(path);
            } else {
                files.push(path.to_string_lossy().into_owned());
            }
        }
    }
    files.sort();
    files
}

/// Uploads every file below `folder`, each on its own (more than ten ask first).
fn upload_folder(
    ctx: &mut Ctx,
    d: &TasksDeps,
    folder: &str,
    run: (Option<&Value>, bool),
) -> Result<(), CommandError> {
    let files = files_below(d, Path::new(folder));
    // A folder without files has nothing to upload
    if files.is_empty() {
        return Err(nothing_to_upload("tasks.folder_empty"));
    }
    upload_files(ctx, &files, run)
}

command!(
    JobFolder,
    "tasks.job_folder",
    UploadJobParams,
    meta_any("cmd.tasks.job_folder"),
    |ctx, p| {
        let Some(folder) = p.file.filter(|f| !f.is_empty()) else {
            return Err(CommandError::InvalidParams("no folder to upload".to_owned()));
        };
        let d = deps(ctx)?;
        upload_folder(ctx, &d, &folder, (p.task_settings.as_ref(), p.workflow.is_some()))
    }
);

/// The clipboard text, when it holds any.
fn clipboard_text(d: &TasksDeps) -> Option<String> {
    // A clipboard that cannot be read holds nothing for the job
    d.clipboard.read_text().ok().flatten().filter(|t| !t.is_empty())
}

/// The URL the URL windows start with: the clipboard text when it is a valid URL, else nothing.
// Ported: $TS upload-tasks-service.ts `clipboardUrl` (Original: URLHelpers.IsValidURL on the clipboard text)
fn clipboard_url(d: &TasksDeps) -> String {
    clipboard_text(d)
        .map(|text| text.trim().to_owned())
        .filter(|text| sx_name_pattern::is_valid_url(text))
        .unwrap_or_default()
}

/// Opens a prompt window.
fn open_prompt(ctx: &mut Ctx, prompt: Prompt) -> Result<(), CommandError> {
    ctx.write::<TasksState, _>(|s| {
        s.ui.prompt = Some(prompt);
        // A new question starts without the settings, prefill and box of the one it replaces; the job that has some
        // sets them after
        s.ui.prompt_task_settings = None;
        s.ui.prompt_text = String::new();
        s.ui.prompt_offer_dont_show = false;
        // Every opening is a new question, also when it replaces the one still open
        s.ui.prompt_seq += 1;
        s.revision += 1;
    })?;
    Ok(())
}

command!(
    JobText,
    "tasks.job_text",
    UploadJobParams,
    meta_any("cmd.tasks.job_text"),
    |ctx, p| {
        // Without text the original's text window asks for it, starting with the clipboard text
        // Ported: $TS upload-tasks-service.ts `uploadTextDialog` (`initial` = the clipboard text)
        let Some(text) = p.file.filter(|t| !t.is_empty()) else {
            let d = deps(ctx)?;
            let initial = clipboard_text(&d).unwrap_or_default();
            open_prompt(ctx, Prompt::Text)?;
            ctx.write::<TasksState, _>(|s| s.ui.prompt_text = initial)?;
            return Ok(());
        };
        ctx.enqueue(CommandRequest {
            id: "tasks.add".into(),
            params: json!({
                "job": "TextUpload", "dataType": "text", "fileName": "text",
                "plan": { "named": { "name": crate::pipeline::PLAN_TEXT, "input": null } },
                "payload": { "text": text },
            }),
        });
        Ok(())
    }
);

command!(
    JobShorten,
    "tasks.job_shorten",
    UploadJobParams,
    meta_any("cmd.tasks.job_shorten"),
    |ctx, p| {
        // A given URL is a direct request (the window's answer, the clipboard job, a launch argument)
        let Some(url) = p.file.filter(|f| !f.is_empty()) else {
            // Without one the window always asks, prefilled with the clipboard URL: the clipboard alone never starts the job
            // Ported: $TS upload-tasks-service.ts `shortenUrlDialog`
            let d = deps(ctx)?;
            let initial = clipboard_url(&d);
            return open_prompt(
                ctx,
                Prompt::Url {
                    shorten: true,
                    initial,
                },
            );
        };
        // Only a web or FTP address can be shortened
        if !sx_name_pattern::is_supported_input_url(url.trim()) {
            return Err(nothing_to_upload("tasks.url_invalid"));
        }
        ctx.enqueue(CommandRequest {
            id: "tasks.add".into(),
            params: json!({
                "job": "ShortenUrl", "dataType": "text", "fileName": "url",
                "plan": { "fixed": [{ "kind": "upload", "args": null }] },
                "payload": { "job": "ShortenUrl", "url": url.trim() },
            }),
        });
        Ok(())
    }
);

command!(
    JobUrl,
    "tasks.job_url",
    UploadJobParams,
    meta_any("cmd.tasks.job_url"),
    |ctx, p| {
        // Without a URL the window asks for it, prefilled with the clipboard URL
        // Ported: $TS upload-tasks-service.ts `uploadUrlDialog`
        let Some(url) = p.file.filter(|f| !f.is_empty()) else {
            let d = deps(ctx)?;
            let initial = clipboard_url(&d);
            return open_prompt(
                ctx,
                Prompt::Url {
                    shorten: false,
                    initial,
                },
            );
        };
        // Only a web or FTP address can be downloaded
        if !sx_name_pattern::is_supported_input_url(url.trim()) {
            return Err(nothing_to_upload("tasks.url_invalid"));
        }
        // The upload step downloads the URL and sends the file
        ctx.enqueue(CommandRequest {
            id: "tasks.add".into(),
            params: json!({
                "job": "FileUpload", "dataType": "file", "fileName": "download",
                "plan": { "fixed": [{ "kind": "upload", "args": null }] },
                "payload": { "job": "FileUpload", "dataType": "file", "downloadUrl": url.trim() },
            }),
        });
        Ok(())
    }
);

/// Params of `tasks.job_native_message`.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeMessageParams {
    /// The message file the native host wrote (absolute path).
    pub file: String,
    /// The default task settings: the message's picture runs with them.
    #[serde(default)]
    pub task_settings: Value,
}

command!(
    JobNativeMessage,
    "tasks.job_native_message",
    NativeMessageParams,
    meta_any("cmd.tasks.job_native_message"),
    |ctx, p| {
        let d = deps(ctx)?;
        // The file is read, deleted and acted on; a file that is no message does nothing (the outcome is not an error)
        let _ = crate::native_message::handle(ctx, &d, &p.file, &p.task_settings);
        Ok(())
    }
);

/// The task that shares `url` with the URL sharing service: it uploads nothing and ends without a toast.
fn share_url_request(url: &str) -> CommandRequest {
    CommandRequest {
        id: "tasks.add".into(),
        params: json!({
            "job": "ShareUrl", "dataType": "text", "fileName": "url",
            "plan": { "fixed": [{ "kind": "upload", "args": null }] },
            "payload": { "job": "ShareUrl", "url": url },
        }),
    }
}

/// What the clipboard holds, in the original's order: picture, files, text.
fn snapshot(d: &TasksDeps) -> ClipboardSnapshot {
    // A picture first
    if let Ok(Some(png)) = d.clipboard.read_image() {
        // A picture that does not decode counts as nothing usable
        if let Ok(img) = sx_codecs::decode_image_raw(&png.bytes) {
            // The window previews the clipboard's own PNG, so it keeps the bytes next to the size
            return ClipboardSnapshot::Image {
                width: img.width(),
                height: img.height(),
                png: png.bytes,
            };
        }
    }
    // Then files
    if let Ok(files) = d.clipboard.read_files()
        && !files.is_empty()
    {
        // A clipboard holding files is a file list
        return ClipboardSnapshot::Files(files.iter().map(|f| f.to_string_lossy().into_owned()).collect());
    }
    // Then text
    clipboard_text(d).map_or(ClipboardSnapshot::Empty, ClipboardSnapshot::Text)
}

command!(
    JobClipboard,
    "tasks.job_clipboard",
    UploadJobParams,
    meta_any("cmd.tasks.job_clipboard"),
    |ctx, p| {
        let d = deps(ctx)?;
        // The Upload menu's variant asks first while the viewer is on, and offers the box that turns it off; with the
        // viewer off it uploads at once like the plain job
        // Original: UploadManager.ClipboardUploadMainWindow; ported from: $TS `clipboardUploadMainWindow`
        if p.main_window && is_viewer_on(&d) {
            return open_clipboard_viewer(ctx, &d, p.task_settings, true);
        }
        // One task per kind of content
        match snapshot(&d) {
            ClipboardSnapshot::Image { .. } => {
                // The pixels go to the pipeline's slot; the task encodes and uploads them
                let png = d
                    .clipboard
                    .read_image()
                    .ok()
                    .flatten()
                    .ok_or_else(|| nothing_to_upload("tasks.clipboard_empty"))?;
                let image = sx_codecs::decode_image_raw(&png.bytes)
                    .map_err(|e| CommandError::InvalidParams(format!("{e:?}")))?;
                // The picture runs the after-capture tasks of the job only when `ProcessImagesDuringClipboardUpload` is on;
                // otherwise it is only uploaded (`$TS` `clipboardUpload`)
                let process = p
                    .task_settings
                    .as_ref()
                    .filter(|s| processes_images(s, "ProcessImagesDuringClipboardUpload"));
                start_picture_task(
                    ctx,
                    &d,
                    image,
                    ("ClipboardUpload", "clipboard"),
                    process,
                    Value::Null,
                )?;
            }
            ClipboardSnapshot::Files(files) => {
                // Each file uploads on its own
                for file in files {
                    upload_file(
                        ctx,
                        &d,
                        &file,
                        &[],
                        (p.task_settings.as_ref(), p.workflow.is_some()),
                    )?;
                }
            }
            ClipboardSnapshot::Text(text) => {
                // The job's own settings decide what the text becomes (none given: the original's defaults, all off)
                let settings = ClipboardTextSettings::from_task_settings(
                    p.task_settings.as_ref().unwrap_or(&Value::Null),
                );
                let is_folder = |path: &str| d.fs.stat(Path::new(path)).is_ok_and(|stat| stat.is_dir);
                let request = match text_action(&text, &settings, &is_folder) {
                    // The file behind the URL is downloaded and uploaded
                    TextAction::DownloadUrl => CommandRequest {
                        id: "tasks.job_url".into(),
                        params: json!({ "file": text.trim() }),
                    },
                    // The URL is shortened
                    TextAction::ShortenUrl => CommandRequest {
                        id: "tasks.job_shorten".into(),
                        params: json!({ "file": text.trim() }),
                    },
                    // The URL goes to the sharing service: a share task uploads nothing and ends without a toast
                    TextAction::ShareUrl => share_url_request(text.trim()),
                    // The folder is indexed by the indexer and its text uploaded
                    TextAction::IndexFolder => CommandRequest {
                        id: "tools.indexer.index".into(),
                        params: json!({ "file": text }),
                    },
                    // Any other text uploads as text, inside the job's `TextCustom` wrapper when it has one
                    TextAction::UploadText => CommandRequest {
                        id: "tasks.job_text".into(),
                        params: json!({
                            "file": wrap_custom_text(text.trim(), p.task_settings.as_ref().unwrap_or(&Value::Null)),
                        }),
                    },
                };
                ctx.enqueue(request);
            }
            ClipboardSnapshot::Empty => {
                // Nothing to upload
                return Err(nothing_to_upload("tasks.clipboard_empty"));
            }
        }
        Ok(())
    }
);

/// Params of `tasks.debug_test`.
#[derive(Deserialize, Serialize)]
pub struct DebugTestParams {
    /// The Debug ▸ Test entry.
    pub command: DebugTest,
}

command!(
    DebugTestUpload,
    "tasks.debug_test",
    DebugTestParams,
    meta_ui("cmd.tasks.debug_test"),
    |ctx, p| {
        // Original: `MainWindowIntegration.Execute`; the tests send through the normal upload tasks, so the chosen
        // destinations are what the user checks
        match p.command {
            // The fixed text goes through the text job
            DebugTest::TestTextUpload => ctx.enqueue(CommandRequest {
                id: "tasks.job_text".into(),
                params: json!({ "file": TEST_TEXT }),
            }),
            // The website link goes through the shorten job
            DebugTest::TestUrlShortener => ctx.enqueue(CommandRequest {
                id: "tasks.job_shorten".into(),
                params: json!({ "file": TEST_URL }),
            }),
            // The website link goes to the sharing service
            DebugTest::TestUrlSharing => ctx.enqueue(share_url_request(TEST_URL)),
            DebugTest::TestImageUpload | DebugTest::TestFileUpload => {
                let d = deps(ctx)?;
                let logo = debug_test::logo().map_err(|e| CommandError::InvalidParams(format!("{e:?}")))?;
                // Only "Upload image to host" runs: no save, no copy, no windows (`$TS` `testImageSettings`)
                let only_upload = json!({ "AfterCaptureJob": "UploadImageToHost" });
                // The file test sends the same picture through the file uploader (the upload step reads this member)
                let payload = if p.command == DebugTest::TestFileUpload {
                    json!({ "viaFileDestination": true })
                } else {
                    Value::Null
                };
                start_picture_task(ctx, &d, logo, ("", "logo"), Some(&only_upload), payload)?;
            }
        }
        Ok(())
    }
);

/// Whether `ShowClipboardContentViewer` is on; the original's default (on) holds until an upload step follows the document.
fn is_viewer_on(d: &TasksDeps) -> bool {
    d.pipeline
        .upload_pipeline()
        .is_none_or(|up| up.settings().show_clipboard_viewer)
}

/// Opens the clipboard window: it shows what would upload and asks first; `offer_box` adds "Don't show this window again".
fn open_clipboard_viewer(
    ctx: &mut Ctx,
    d: &TasksDeps,
    task_settings: Option<Value>,
    offer_box: bool,
) -> Result<(), CommandError> {
    open_prompt(ctx, Prompt::Clipboard(snapshot(d)))?;
    // The answer starts `tasks.job_clipboard`, which decides by these settings, so they wait with the prompt
    ctx.write::<TasksState, _>(|s| {
        s.ui.prompt_task_settings = task_settings;
        s.ui.prompt_offer_dont_show = offer_box;
    })?;
    Ok(())
}

command!(
    JobClipboardViewer,
    "tasks.job_clipboard_viewer",
    UploadJobParams,
    meta_any("cmd.tasks.job_clipboard_viewer"),
    |ctx, p| {
        let d = deps(ctx)?;
        // The job's own variant always asks, and never offers the box (only the Upload menu's variant does)
        open_clipboard_viewer(ctx, &d, p.task_settings, false)
    }
);

/// Params of `tasks.prompt_answer`.
#[derive(Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PromptAnswerParams {
    /// The user cancelled.
    pub cancel: bool,
    /// The typed URL or text.
    pub value: Option<String>,
    /// The clipboard window's box "Don't show this window again" was ticked.
    pub dont_show_again: bool,
}

command!(
    PromptAnswer,
    "tasks.prompt_answer",
    PromptAnswerParams,
    meta_ui("cmd.tasks.prompt_answer"),
    |ctx, p| {
        // The prompt closes whatever the answer is
        let (prompt, task_settings) = ctx.write::<TasksState, _>(|s| {
            s.revision += 1;
            (s.ui.prompt.take(), s.ui.prompt_task_settings.take())
        })?;
        let Some(prompt) = prompt else {
            return Err(CommandError::InvalidParams("no prompt is open".to_owned()));
        };
        // The box turns the clipboard viewer off whatever the answer; the settings feature saves the document
        // Ported: $TS upload-tasks-service.ts `showClipboardViewer` (`showClipboardContentViewer: false`, saved)
        if p.dont_show_again && matches!(prompt, Prompt::Clipboard(_)) {
            ctx.enqueue(CommandRequest {
                id: "settings.set".into(),
                params: json!({
                    "section": "application",
                    "path": "ShowClipboardContentViewer",
                    "value": false,
                }),
            });
        }
        // A cancel starts nothing
        if p.cancel {
            return Ok(());
        }
        // The job that asked gets its settings back with the answer (none for the prompts of jobs that read none)
        let value = json!({ "file": p.value, "taskSettings": task_settings });
        // The answer starts the job the prompt stood for
        let id = match prompt {
            Prompt::Clipboard(_) => "tasks.job_clipboard",
            Prompt::Url { shorten: true, .. } => "tasks.job_shorten",
            Prompt::Url { shorten: false, .. } => "tasks.job_url",
            Prompt::Text => "tasks.job_text",
        };
        ctx.enqueue(CommandRequest {
            id: id.into(),
            params: value,
        });
        Ok(())
    }
);

/// Params of `tasks.show_response`.
#[derive(Deserialize, Serialize)]
pub struct ShowResponseParams {
    /// The task whose response to show; none closes the window.
    pub task: Option<u64>,
}

command!(
    ShowResponse,
    "tasks.show_response",
    ShowResponseParams,
    meta_ui("cmd.tasks.show_response"),
    |ctx, p| {
        ctx.write::<TasksState, _>(|s| {
            s.ui.response_task = p.task;
            s.revision += 1;
        })?;
        Ok(())
    }
);

/// Params of `tasks.show_drop_window`.
#[derive(Deserialize, Serialize)]
pub struct ShowDropWindowParams {
    /// Whether the window is asked for; the job's own params carry none, which asks for it.
    #[serde(default = "yes")]
    pub open: bool,
}

/// The default of a flag that is on unless said otherwise.
fn yes() -> bool {
    true
}

command!(
    ShowDropWindow,
    "tasks.show_drop_window",
    ShowDropWindowParams,
    meta_any("cmd.tasks.show_drop_window"),
    |ctx, p| {
        // The `DragDropUpload` job opens the drag-and-drop upload window (`$TS` `index.ts:1146`, `openDropWindow`)
        ctx.write::<TasksState, _>(|s| {
            s.ui.drop_window = p.open;
            s.revision += 1;
        })?;
        Ok(())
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
        // The QR step's link opens the QR code window, whichever way the queue moves on
        if let Some(link) = p.report.patch.qr_code.clone() {
            ctx.enqueue(CommandRequest {
                id: "tools.qr.open".into(),
                params: json!({ "file": link }),
            });
        }
        // The `%i` counter a name of this step moved on goes into the application settings, which the settings feature saves
        // after a pause (Original: `TaskHelpers.GetFileName` writes `NameParser.AutoIncrementNumber` to
        // `NameParserAutoIncrementNumber`; `$TS` `image-task-service.ts`). A step that made no name leaves it alone.
        if let Some(number) = deps(ctx)?.pipeline.counter_to_save() {
            ctx.enqueue(CommandRequest {
                id: "settings.set".into(),
                params: json!({
                    "section": "application",
                    "path": "NameParserAutoIncrementNumber",
                    "value": number,
                }),
            });
        }
        // The accepted question of a batch (S-PIPE-06) starts the other files, one upload task each
        for file in p.report.patch.start_files.iter().flatten() {
            ctx.enqueue(upload_file_request(file, &[], None));
        }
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
    /// The drag-and-drop upload window's settings.
    #[serde(default)]
    pub drop_window: Option<crate::drop_window::DropWindowSettings>,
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
            if let Some(v) = p.drop_window {
                s.drop_window = v;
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
    /// The tasks in the order the window shows them; the thumbnail click that opens the viewer pages through their pictures.
    #[serde(default)]
    pub order: Vec<u64>,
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
pub(crate) fn copy_text(ctx: &mut Ctx, d: &Arc<TasksDeps>, text: String) {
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

/// Params of `clipboard.copy_image`.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CopyImageParams {
    /// The picture file to put on the clipboard.
    pub file_path: String,
}

command!(
    CopyImage,
    "clipboard.copy_image",
    CopyImageParams,
    meta_ui("cmd.clipboard.copy_image"),
    |ctx, p| {
        // A window without a picture file has nothing to copy
        if p.file_path.is_empty() {
            return Err(CommandError::InvalidParams(
                "filePath must not be empty".to_owned(),
            ));
        }
        let d = deps(ctx)?;
        ctx.effect(Effect {
            name: "tasks.copy_image",
            run: Box::new(move |_env| {
                // The clipboard takes PNG only: the file, whatever its format, is decoded and put on it as a PNG
                // (original `ClipboardHelpers.CopyImageFromFile`). A file that is unreadable or no picture, or a
                // clipboard that refuses, is a quiet no-op, as for the text copies
                if let Some(png) =
                    d.fs.read(Path::new(&p.file_path))
                        .ok()
                        .and_then(menu_actions::png_of)
                {
                    let _ = d.clipboard.write_image(&png);
                }
                None
            }),
            failure: None,
        });
        Ok(())
    }
);

/// What a launch effect opens.
pub(crate) enum Launch {
    Url(String),
    Path(String),
    Reveal(String),
}

/// Hands a URL or path to the OS as a recorded effect.
pub(crate) fn launch(ctx: &mut Ctx, d: &Arc<TasksDeps>, what: Launch) {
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

/// What the user is told when the Trash refuses a file: the English text of the message `tasks-trash_failed`. The tip
/// takes plain text (as the update feature's tips do) and names no file, so no user content reaches the toast.
const TRASH_FAILED_TIP: &str = "The file could not be moved to the Trash.";

/// Sends a file to the Trash as a recorded effect, the way the toast's Delete button and the task list's "Delete file"
/// do. Original: `NotificationWindow` `ToastClickAction.DeleteFile` and `UploadInfoManager.DeleteFiles` call
/// `FileHelpers.DeleteFile(path, true)`, the Recycle Bin (`$TS` deleted for good, a deviation that is not followed).
pub(crate) fn trash_file(ctx: &mut Ctx, d: &Arc<TasksDeps>, name: &'static str, path: PathBuf) {
    let d = Arc::clone(d);
    ctx.effect(Effect {
        name,
        run: Box::new(move |_env| {
            // Never a permanent delete here: a path that is gone is `Ok`, a refusal leaves the file where it is
            match d.fs.trash(&path) {
                Ok(()) => None,
                // The failure is not swallowed: the user is told with an informational tip (convention §11.4)
                Err(_) => Some(CommandRequest {
                    id: "notifications.show_tip".into(),
                    params: json!({ "text": TRASH_FAILED_TIP }),
                }),
            }
        }),
        failure: None,
    });
}

/// A non-empty option.
fn some(v: &Option<String>) -> Option<String> {
    v.clone().filter(|s| !s.is_empty())
}

/// Runs program `index` of the Actions list on the task's file, switched on for this run. The list changed under the menu, or
/// the task has no file: not applicable (`$TS` `task-actions-service.ts` `run-action:`).
fn run_action(ctx: &mut Ctx, d: &Arc<TasksDeps>, index: &str, first: &TaskRecord) -> ActionOutput {
    // The program as the settings document spells it
    let program = index
        .parse::<usize>()
        .ok()
        .and_then(|i| d.pipeline.settings().external_programs.get(i).cloned());
    // The file has to be there for a program to work on it
    let path = some(&first.file_path).filter(|p| d.fs.stat(Path::new(p)).is_ok());
    // Either one missing: the menu was built before the list or the file changed
    let (Some(mut program), Some(path)) = (program, path) else {
        // Nothing runs
        return ActionOutput::no("not-applicable");
    };
    // The run is the user's own choice, so the program's own switch does not matter
    if let Some(entry) = program.as_object_mut() {
        entry.insert("IsActive".to_owned(), json!(true));
    }
    // The actions feature runs the program as a job
    ctx.enqueue(CommandRequest {
        id: "actions.run".into(),
        params: json!({ "program": program, "input": path }),
    });
    ActionOutput::ok()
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
    // Program N of the Actions list runs on the first task's file (`$TS` `run-action:N`)
    if let Some(index) = action.strip_prefix("run-action:") {
        return run_action(ctx, d, index, first);
    }
    // One arm per action name.
    match action {
        "open-url" => open(ctx, some(&first.result.url).map(Launch::Url)),
        "open-shortened-url" => open(ctx, some(&first.result.shortened_url).map(Launch::Url)),
        "open-thumbnail-url" => open(ctx, some(&first.result.thumbnail_url).map(Launch::Url)),
        "open-deletion-url" => open(ctx, some(&first.result.deletion_url).map(Launch::Url)),
        // The response window's "Open response URL": the URL the destination's last response came from
        "open-response-url" => open(ctx, some(&first.result.response_url).map(Launch::Url)),
        // The response window opens for the task, also when it has no response (the window says so; `$TS` `showResponse`)
        "show-response" => match ctx.write::<TasksState, _>(|s| {
            s.ui.response_task = Some(first.id.0);
            s.revision += 1;
        }) {
            Ok(()) => ActionOutput::ok(),
            // Without the tasks state the host has no response window, the answer of a host without the hook
            Err(_) => ActionOutput::no("not-available-yet"),
        },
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
        // The thumbnail click `OpenURL` opens the result text: the short URL, else the URL (no file fallback).
        "open-result-url" => open(
            ctx,
            some(&first.result.shortened_url)
                .or_else(|| some(&first.result.url))
                .map(Launch::Url),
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
            // A file only goes to the Trash after the user said yes.
            if !confirmed {
                return ActionOutput::no("cancelled");
            }
            // A task without a file has nothing to delete.
            let Some(path) = some(&first.file_path) else {
                return ActionOutput::no("not-applicable");
            };
            // The file goes to the Trash (Original: `UploadInfoManager.DeleteFiles`, `FileHelpers.DeleteFile(path, true)`);
            // a missing file is already what the user wants
            trash_file(ctx, d, "tasks.delete_file", PathBuf::from(path));
            ActionOutput::ok()
        }
        // The picture's size as text, width first (`$TS` `copy-image-dimensions`)
        "copy-image-dimensions" => {
            // Without a file there is no picture
            let Some(path) = some(&first.file_path) else {
                return ActionOutput::no("not-applicable");
            };
            let d = Arc::clone(d);
            ctx.effect(Effect {
                name: "tasks.copy_image_dimensions",
                run: Box::new(move |_env| {
                    // A file that is not a picture, or a clipboard that refuses, copies nothing
                    if let Some(image) =
                        d.fs.read(Path::new(&path))
                            .ok()
                            .and_then(|bytes| sx_codecs::decode_image(&bytes, false).ok())
                    {
                        let _ = d
                            .clipboard
                            .write_text(&format!("{} x {}", image.width(), image.height()));
                    }
                    None
                }),
                failure: None,
            });
            ActionOutput::ok()
        }
        // The editor opens the task's picture (`$TS` `edit-image`)
        "edit-image" => {
            // Without a file there is no picture
            let Some(path) = some(&first.file_path) else {
                return ActionOutput::no("not-applicable");
            };
            ctx.enqueue(CommandRequest {
                id: "editor.open".into(),
                params: json!({ "file": path }),
            });
            ActionOutput::ok()
        }
        // The copies of the file, the thumbnail and the text of the first task (`$TS` `task-actions-service.ts:228-259`)
        "copy-file" | "copy-thumbnail-file" | "copy-image" | "copy-thumbnail-image" | "copy-text" => {
            menu_actions::copy(ctx, d, action, first)
        }
        // The tool windows on the first task's file, as the History window opens them (`$TS` `index.ts:512-515, 540-543`)
        "beautify-image" | "add-effects" | "pin" | "analyze-image" | "trim-video" | "trim-gif" => {
            menu_actions::open_tool(ctx, d, action, first)
        }
        // The pictures of the whole selection in selection order (`$TS` `task-actions-service.ts:301-311`)
        "combine-horizontal" | "combine-vertical" => menu_actions::combine(ctx, d, action, recs),
        // Upload and the other actions belong to later cards.
        _ => ActionOutput::no("not-available-yet"),
    }
}

/// Runs an action on the selection.
pub struct Action;

/// What the user is told when an action has nothing to work on.
const NOT_APPLICABLE_TIP: &str = "This does not work for this item. Its file may have been moved or deleted.";

/// Tells the user that an action did nothing because it does not apply; `done` is passed on.
fn tell_refused(ctx: &mut Ctx, done: ActionOutput) -> ActionOutput {
    // A question answered with No, or no selection, needs no word
    if done.reason.as_deref() == Some("not-applicable") {
        ctx.enqueue(CommandRequest {
            id: "notifications.show_tip".into(),
            params: json!({ "text": NOT_APPLICABLE_TIP }),
        });
    }
    done
}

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
            // The thumbnail clicks that open the viewer also need the order the window shows the tasks in
            thumbnail_click::DEFAULT | thumbnail_click::VIEW_IMAGE => {
                let done = thumbnail_click::run(ctx, &d, &p.action, (&recs, &p.order));
                Ok(tell_refused(ctx, done))
            }
            other => {
                let done = act(ctx, &d, other, &recs, p.confirmed);
                Ok(tell_refused(ctx, done))
            }
        }
    }
}

/// Registers every command.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    // Creating tasks.
    ins.command::<Add>()?;
    ins.command::<StartImage>()?;
    ins.command::<StartFile>()?;
    // The upload jobs of the original's `HotkeyType`
    ins.command::<JobFile>()?;
    ins.command::<FilesPicked>()?;
    ins.command::<JobFolder>()?;
    ins.command::<JobText>()?;
    ins.command::<JobShorten>()?;
    ins.command::<JobUrl>()?;
    ins.command::<JobNativeMessage>()?;
    ins.command::<JobClipboard>()?;
    ins.command::<JobClipboardViewer>()?;
    ins.command::<DebugTestUpload>()?;
    ins.command::<PromptAnswer>()?;
    ins.command::<ShowResponse>()?;
    ins.command::<ShowDropWindow>()?;
    // The buttons of the completion toast
    crate::toast_actions::install(ins)?;
    // Each file or folder job runs its own command
    for (job, command) in [
        (JobKind::FileUpload, "tasks.job_file"),
        // The drop window takes the files; each dropped file then runs the file upload
        (JobKind::DragDropUpload, "tasks.show_drop_window"),
        (JobKind::FolderUpload, "tasks.job_folder"),
        (JobKind::UploadText, "tasks.job_text"),
        (JobKind::ShortenURL, "tasks.job_shorten"),
        (JobKind::UploadURL, "tasks.job_url"),
        (JobKind::ClipboardUpload, "tasks.job_clipboard"),
        (
            JobKind::ClipboardUploadWithContentViewer,
            "tasks.job_clipboard_viewer",
        ),
    ] {
        ins.job_handler(JobHandler { job, command })?;
    }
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
    // The picture copies of the preview menu and the after-upload window
    ins.command::<CopyImage>()?;
    ins.command::<Action>()
}
