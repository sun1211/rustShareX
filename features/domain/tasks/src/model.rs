//! Data of the task queue: states, steps, what a step reports and the record of one task.
//!
//! Original: `TaskManager`/`WorkerTask` (`TaskInfo.Status`, `TaskResult`). Ported from: `$TS packages/core/src/
//! services/task-service/types.ts`.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sx_contracts::ids::TaskId;

/// What a paused task asks the user.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AwaitKind {
    /// The quick task menu.
    QuickTask,
    /// The after-capture window.
    AfterCapture,
    /// The before-upload window (S-PIPE-02): which destination to upload to.
    BeforeUpload,
    /// The image editor.
    Editor,
    /// The image effects window: which preset to apply (`ShowImageEffectsWindowAfterCapture`).
    EffectsChoice,
    /// A file with this name exists.
    FileExists,
    /// Where to save.
    SavePath,
    /// A yes/no question.
    Confirm,
}

/// Why a task failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FailKind {
    /// A step reported an error.
    Step,
    /// No executor is registered for a step kind.
    MissingExecutor,
    /// No planner is registered for the plan name.
    MissingPlanner,
    /// A risky step was about to run before the capture was saved (convention §11.4).
    Policy,
    /// A step panicked.
    Panic,
}

/// Where a task is in its life.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TaskState {
    /// Waiting for a free slot.
    Queued,
    /// Plan evaluated, first step not yet running.
    Preparing,
    /// A step runs.
    Working,
    /// Paused: the user must answer.
    AwaitingUser(AwaitKind),
    /// A stop was requested while a step ran.
    Stopping,
    /// Ended by a stop.
    Stopped,
    /// Ended with an error.
    Failed(FailKind),
    /// Ended without error.
    Completed,
}

impl TaskRecord {
    /// A record with nothing done yet, for views and tests that fill in only what they read.
    pub fn blank(id: TaskId, file_name: &str) -> Self {
        Self {
            id,
            job: String::new(),
            data_type: "image".to_owned(),
            file_name: file_name.to_owned(),
            plan: Plan::Fixed(Vec::new()),
            steps: None,
            cursor: 0,
            state: TaskState::Queued,
            epoch: 0,
            in_flight: false,
            retries: 0,
            stop_requested: false,
            errors: Vec::new(),
            progress: 0,
            status_text: String::new(),
            file_path: None,
            start_path: None,
            volatile: false,
            persisted: false,
            recovery_name: None,
            url_expected: false,
            result: ResultInfo::default(),
            answer: None,
            question: None,
            payload: Value::Null,
            start_ms: None,
            end_ms: None,
        }
    }
}

impl TaskState {
    /// The task ended; only retry (Failed/Stopped) or remove still apply.
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Stopped | Self::Failed(_) | Self::Completed)
    }

    /// The task holds a slot of the concurrency limit (original: Preparing, Working, Stopping).
    pub fn is_active(self) -> bool {
        matches!(
            self,
            Self::Preparing | Self::Working | Self::AwaitingUser(_) | Self::Stopping
        )
    }

    /// Stable name used in events and the task list.
    pub fn name(self) -> &'static str {
        match self {
            Self::Queued => "InQueue",
            Self::Preparing => "Preparing",
            Self::Working | Self::AwaitingUser(_) => "Working",
            Self::Stopping => "Stopping",
            Self::Stopped => "Stopped",
            Self::Failed(_) => "Failed",
            Self::Completed => "Completed",
        }
    }
}

/// The user's answer to an [`AwaitKind`] question.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Decision {
    /// Yes / continue.
    Accept,
    /// No.
    Reject,
    /// Close the dialog: the task stops.
    Cancel,
    /// A menu or action pick.
    Choice(String),
    /// A chosen path.
    Path(String),
}

/// One step of a task, run by the executor registered for `kind`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepSpec {
    /// Executor key (`save-file`, `upload`…).
    pub kind: String,
    /// Executor input; never user content that must not be logged.
    #[serde(default)]
    pub args: Value,
}

impl StepSpec {
    /// A step without arguments.
    pub fn new(kind: &str) -> Self {
        Self {
            kind: kind.to_owned(),
            args: Value::Null,
        }
    }
}

/// How a step ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    /// Move on to the next step.
    Done,
    /// A quiet stop (cancelled, `{stop:true}` in the original).
    Stop,
    /// Pause; the step runs again with the answer.
    Await(AwaitKind),
    /// The step failed with this text.
    Fail(FailKind, String),
}

/// Changes a step makes to its task.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Patch {
    /// Final local file.
    pub file_path: Option<String>,
    /// The capture reached the disk, so a crash cannot lose it.
    pub persisted: Option<bool>,
    /// File name inside the recovery folder.
    pub recovery_name: Option<String>,
    /// Display file name.
    pub file_name: Option<String>,
    /// Result URL.
    pub url: Option<String>,
    /// Shortened URL.
    pub shortened_url: Option<String>,
    /// Thumbnail URL.
    pub thumbnail_url: Option<String>,
    /// Deletion URL.
    pub deletion_url: Option<String>,
    /// Local thumbnail file.
    pub thumbnail_path: Option<String>,
    /// Uploader host.
    pub host: Option<String>,
    /// The destination's raw response text (shown by the response window).
    pub response: Option<String>,
    /// The HTTP status of the destination's last response (the response window's status line).
    pub response_status: Option<u16>,
    /// The URL that response came from.
    pub response_url: Option<String>,
    /// That response's headers in order (the response window redacts the credentials when it shows them).
    pub response_headers: Vec<(String, String)>,
    /// The after-upload window is to open for this result.
    pub show_window: Option<bool>,
    /// The after-upload window closes by itself a minute after it opened (`AutoCloseAfterUploadForm` of the task).
    pub auto_close_window: Option<bool>,
    /// A URL was promised (errors are then forgiven when it exists).
    pub url_expected: Option<bool>,
    /// The file a paused step asks about (the file-exists question names the taken path).
    pub question: Option<String>,
    /// What the window of a paused step shows (the quick task presets, the after-capture preview); it is kept in the
    /// `dialog` member of the task payload, where the pipeline windows read it.
    pub dialog: Option<Value>,
    /// The steps that follow this one, when the step decided them: the answers of the interactive steps change the
    /// flags of the run, so the work behind them is planned only once they are answered.
    pub rest: Option<Vec<StepSpec>>,
    /// The link the QR code window is to show (`AfterUploadTasks.ShowQRCode`); the queue does not keep it, the step-done
    /// command asks the QR tool to open with it.
    pub qr_code: Option<String>,
    /// The uploaded picture's size in pixels, for the size badge of the after-upload window.
    pub image_size: Option<(u32, u32)>,
    /// The user's clipboard formats (`ClipboardContentFormats`: description and format), for the Custom rows of the
    /// after-upload window.
    pub custom_formats: Option<Vec<(String, String)>>,
    /// The other files of an upload batch; the queue does not keep them, the step-done command starts one upload task
    /// for each once the batch's question (S-PIPE-06) was accepted.
    pub start_files: Option<Vec<String>>,
}

/// Everything a finished step tells the queue.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepReport {
    /// How it ended.
    pub outcome: Outcome,
    /// New status text.
    #[serde(default)]
    pub status_text: Option<String>,
    /// New progress 0..=100.
    #[serde(default)]
    pub progress: Option<u8>,
    /// Errors to add to the task result.
    #[serde(default)]
    pub errors: Vec<String>,
    /// Changes to the task.
    #[serde(default)]
    pub patch: Patch,
}

impl StepReport {
    /// A report with just an outcome.
    pub fn new(outcome: Outcome) -> Self {
        Self {
            outcome,
            status_text: None,
            progress: None,
            errors: Vec::new(),
            patch: Patch::default(),
        }
    }

    /// The step succeeded.
    pub fn done() -> Self {
        Self::new(Outcome::Done)
    }

    /// The step failed with a plain error.
    pub fn fail(text: &str) -> Self {
        Self::new(Outcome::Fail(FailKind::Step, text.to_owned()))
    }
}

/// Where a task's steps come from. Evaluated when the task starts, not when it is added.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Plan {
    /// A fixed list.
    Fixed(Vec<StepSpec>),
    /// A planner registered under `name`, fed `input`.
    Named {
        /// Planner key.
        name: String,
        /// Planner input.
        input: Value,
    },
}

/// URLs and host of a finished upload.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ResultInfo {
    /// Result URL.
    pub url: Option<String>,
    /// Shortened URL.
    pub shortened_url: Option<String>,
    /// Thumbnail URL.
    pub thumbnail_url: Option<String>,
    /// Deletion URL.
    pub deletion_url: Option<String>,
    /// Local thumbnail file.
    pub thumbnail_path: Option<String>,
    /// Uploader host.
    pub host: Option<String>,
    /// The destination's raw response text.
    pub response: Option<String>,
    /// The HTTP status of the destination's last response.
    pub response_status: Option<u16>,
    /// The URL that response came from.
    pub response_url: Option<String>,
    /// That response's headers in order.
    pub response_headers: Vec<(String, String)>,
    /// The after-upload window is to open for this result (`AfterUploadTasks.ShowAfterUploadWindow`).
    pub show_window: bool,
    /// The after-upload window closes by itself a minute after it opened (`AutoCloseAfterUploadForm` of the task).
    pub auto_close_window: bool,
    /// The uploaded picture's size in pixels, when the after-upload window is to open for a picture.
    pub image_size: Option<(u32, u32)>,
    /// The user's clipboard formats (description, format) the after-upload window lists as Custom rows.
    pub custom_formats: Vec<(String, String)>,
}

/// What `tasks.add` needs to create a task.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewTask {
    /// Id supplied by the capturer (events carry one); `None` allocates.
    #[serde(default)]
    pub id: Option<u64>,
    /// Task job name (`Job` in the original: `TaskJob`).
    #[serde(default)]
    pub job: String,
    /// `image`, `text` or `file`.
    #[serde(default = "default_data_type")]
    pub data_type: String,
    /// Display name.
    #[serde(default)]
    pub file_name: String,
    /// The steps.
    pub plan: Plan,
    /// Local file the task starts from, when there is one.
    #[serde(default)]
    pub file_path: Option<String>,
    /// The data exists only in memory.
    #[serde(default)]
    pub volatile: bool,
    /// File name in the recovery folder (a recovered capture).
    #[serde(default)]
    pub recovery_name: Option<String>,
    /// Opaque payload handed to the executors.
    #[serde(default)]
    pub payload: Value,
}

/// Default of [`NewTask::data_type`].
fn default_data_type() -> String {
    "image".to_owned()
}

/// A task in the queue.
#[derive(Clone, Debug)]
pub struct TaskRecord {
    /// Id.
    pub id: TaskId,
    /// Job name.
    pub job: String,
    /// `image`, `text` or `file`.
    pub data_type: String,
    /// Display name.
    pub file_name: String,
    /// Where the steps come from.
    pub plan: Plan,
    /// The steps once evaluated.
    pub steps: Option<Vec<StepSpec>>,
    /// Index of the step to run next (or running).
    pub cursor: usize,
    /// State.
    pub state: TaskState,
    /// Bumped on each step request, stop and retry so a stale completion is ignored.
    pub epoch: u64,
    /// A step job is running.
    pub in_flight: bool,
    /// How often it was retried.
    pub retries: u32,
    /// A stop was asked for.
    pub stop_requested: bool,
    /// Errors of the result.
    pub errors: Vec<String>,
    /// Progress 0..=100.
    pub progress: u8,
    /// Status text.
    pub status_text: String,
    /// Local file.
    pub file_path: Option<String>,
    /// The file the task started from (the recovery file of a recovered capture).
    pub start_path: Option<String>,
    /// The data exists only in memory (until a step persists it).
    pub volatile: bool,
    /// The capture reached the disk.
    pub persisted: bool,
    /// File name in the recovery folder.
    pub recovery_name: Option<String>,
    /// A URL was promised.
    pub url_expected: bool,
    /// Result URLs.
    pub result: ResultInfo,
    /// Answer waiting for the paused step.
    pub answer: Option<Decision>,
    /// The file the paused step asks about.
    pub question: Option<String>,
    /// Payload for executors (released on completion).
    pub payload: Value,
    /// Start time, ms since the epoch.
    pub start_ms: Option<u64>,
    /// End time, ms since the epoch.
    pub end_ms: Option<u64>,
}
