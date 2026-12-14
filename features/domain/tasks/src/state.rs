//! Slices and events of the tasks feature. User content (names, URLs) is skipped when the state is inspected
//! (convention §13); the inspect view shows counters only.

use crate::queue::Queue;
use crate::registry::StepRegistry;
use serde::{Serialize, Serializer};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use sx_contracts::cancel::CancelToken;
use sx_contracts::events::Event;
use sx_contracts::ids::TaskId;
use sx_platform::clipboard::Clipboard;
use sx_platform::dialogs::Dialogs;
use sx_platform::fs::FileSystem;
use sx_platform::launcher::Launcher;
use sx_platform::time::Clock;

/// The platform pieces and handles the commands need (`Command::run` has no `self`).
pub struct TasksDeps {
    /// Step executors and planners.
    pub registry: StepRegistry,
    /// Opens URLs and paths.
    pub launcher: Arc<dyn Launcher>,
    /// Copies results.
    pub clipboard: Arc<dyn Clipboard>,
    /// Deletes result files.
    pub fs: Arc<dyn FileSystem>,
    /// The file dialog of the `FileUpload` job.
    pub dialogs: Arc<dyn Dialogs>,
    /// Time of task start and end, history date.
    pub clock: Arc<dyn Clock>,
    /// The capture pipeline: settings, pixels and the step hooks.
    pub pipeline: Arc<crate::pipeline::Pipeline>,
    /// The upload step's settings, once an upload port is registered.
    pub upload: Mutex<Option<Arc<crate::pipeline::upload::UploadPipeline>>>,
    /// Stop tokens of running steps, by task.
    pub tokens: Mutex<HashMap<u64, CancelToken>>,
}

impl TasksDeps {
    /// Locks the token table; a poisoned lock still holds a usable table.
    pub fn tokens(&self) -> std::sync::MutexGuard<'_, HashMap<u64, CancelToken>> {
        self.tokens.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Holds [`TasksDeps`] in a never-written slice.
#[derive(Clone)]
pub struct TasksEnv(pub Arc<TasksDeps>);

impl Serialize for TasksEnv {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Nothing worth showing.
        serializer.serialize_unit()
    }
}

/// What the clipboard held when a prompt opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClipboardSnapshot {
    /// A picture of this size.
    Image {
        /// Width in pixels.
        width: u32,
        /// Height in pixels.
        height: u32,
        /// The PNG the clipboard held, which the window previews.
        png: Arc<[u8]>,
    },
    /// Text.
    Text(String),
    /// File paths.
    Files(Vec<String>),
    /// Nothing usable.
    Empty,
}

/// A question a job asks before it creates a task (the upload windows S-UPL-01..04).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Prompt {
    /// Show the clipboard content and ask before uploading it.
    Clipboard(ClipboardSnapshot),
    /// Ask for a URL: to download and upload (false) or to shorten (true).
    Url {
        /// Shorten instead of upload.
        shorten: bool,
        /// The text the field starts with: the clipboard URL, empty when the clipboard holds none.
        initial: String,
    },
    /// Ask for the text to upload.
    Text,
}

/// What the windows of the upload jobs are asked to show.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UploadUi {
    /// The open prompt.
    pub prompt: Option<Prompt>,
    /// The effective task settings of the job that opened the prompt, handed back to the job when the prompt is
    /// answered (the clipboard viewer asks first, then uploads by `UploadSettings.ClipboardUpload*`).
    pub prompt_task_settings: Option<serde_json::Value>,
    /// Counts the prompts opened, so a window can tell a new question that replaces the open one from the same one.
    pub prompt_seq: u64,
    /// The text the text window starts with: the clipboard text, empty when it holds none (the URL window's own
    /// prefill rides in `Prompt::Url`).
    pub prompt_text: String,
    /// Whether the clipboard window offers "Don't show this window again": only the Upload menu's variant does.
    pub prompt_offer_dont_show: bool,
    /// The task whose response window is open.
    pub response_task: Option<u64>,
    /// The drag-and-drop upload window is asked for: the `DragDropUpload` job sets it, Esc on the window clears it.
    pub drop_window: bool,
}

/// The queue and what the feature last did.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TasksState {
    /// The queue; its rows hold user content, so inspect skips them.
    #[serde(skip)]
    pub queue: Queue,
    /// Counts every change so a window knows when to refresh.
    pub revision: u64,
    /// The prompts and the response window; their content is user content, so inspect skips it.
    #[serde(skip)]
    pub ui: UploadUi,
    /// Tasks in the queue.
    pub total: usize,
    /// Tasks holding a slot.
    pub active: usize,
    /// The slot limit (0 = unlimited).
    pub limit: usize,
    /// Save finished tasks into the history (setting).
    pub history_save_tasks: bool,
    /// Save only tasks with a URL (setting).
    pub history_check_url: bool,
    /// The `Drop*` members of the application settings, which the drop window follows.
    pub drop_window: crate::drop_window::DropWindowSettings,
}

/// A task was added.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskAdded {
    /// The task.
    pub task: TaskId,
}
impl Event for TaskAdded {}

/// A task changed state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskStatusChanged {
    /// The task.
    pub task: TaskId,
    /// `InQueue`, `Preparing`, `Working`, `Stopping`, `Stopped`, `Failed` or `Completed`.
    pub status: &'static str,
}
impl Event for TaskStatusChanged {}

/// A task's progress changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskProgress {
    /// The task.
    pub task: TaskId,
    /// Percent.
    pub percent: u8,
}
impl Event for TaskProgress {}

/// A task was removed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskRemoved {
    /// The task.
    pub task: TaskId,
}
impl Event for TaskRemoved {}

/// The queue drained.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueueIdle;
impl Event for QueueIdle {}

/// A task ended; carries what the history needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskFinished {
    /// The task.
    pub task: TaskId,
    /// Final status name.
    pub status: &'static str,
    /// `image`, `text` or `file`.
    pub data_type: String,
    /// Display name.
    pub file_name: String,
    /// Local file.
    pub file_path: Option<String>,
    /// Result URL.
    pub url: Option<String>,
    /// Thumbnail URL.
    pub thumbnail_url: Option<String>,
    /// Deletion URL.
    pub deletion_url: Option<String>,
    /// Shortened URL.
    pub shortened_url: Option<String>,
    /// Uploader host.
    pub host: Option<String>,
    /// Local time of the end, `YYYY-MM-DDTHH:MM:SS`.
    pub date_time: String,
}
impl Event for TaskFinished {}
