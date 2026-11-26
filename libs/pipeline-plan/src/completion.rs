//! Task completion rules (`$ORIG WorkerTask` finally block and `TaskManager.Task_TaskCompleted`, flow 06 §6, flow 07 §3).

use sx_contracts::flags::AfterCaptureTasks;

use crate::types::{TaskJob, TaskStatus};

/// Facts about a finished task.
#[derive(Clone, Debug)]
pub struct CompletionInput {
    /// The job kind.
    pub job: TaskJob,
    /// A stop was requested.
    pub stop_requested: bool,
    /// The task collected errors.
    pub has_errors: bool,
    /// Shortened URL, else URL, else the file path.
    pub result_text: String,
    /// The result is a real URL.
    pub has_url: bool,
    /// The after-capture flags of the run.
    pub after_capture: AfterCaptureTasks,
    /// File uploads honour the after-capture tasks.
    pub use_after_capture_tasks_during_file_upload: bool,
    /// The file still exists.
    pub file_path_exists: bool,
    /// An upload was part of the task.
    pub upload_requested: bool,
    /// Every requested upload succeeded.
    pub upload_succeeded: bool,
    /// The URL was copied before the task ended.
    pub url_copied_early: bool,
    /// The clipboard still holds text.
    pub clipboard_holds_text: bool,
    /// History saving is on.
    pub history_save_tasks: bool,
    /// History keeps only entries with a URL.
    pub history_check_url: bool,
    /// Toasts are on.
    pub show_toast: bool,
    /// A full-screen app suppresses toasts.
    pub suppressed_by_fullscreen: bool,
    /// The after-upload window is on.
    pub show_after_upload_window: bool,
    /// The task is an upload job.
    pub is_upload_job: bool,
}

/// Sound to play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    /// The error sound.
    Error,
    /// The task-completed sound.
    TaskCompleted,
}

/// Toast to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toast {
    /// A failure toast.
    Failed,
    /// A completion toast.
    Completed,
}

/// What to do when the task ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompletionDecision {
    /// Final status.
    pub status: TaskStatus,
    /// Write a history entry.
    pub save_history: bool,
    /// Add to the recent tasks.
    pub add_recent: bool,
    /// Sound to play.
    pub sound: Option<Sound>,
    /// Toast to show.
    pub toast: Option<Toast>,
    /// Show the after-upload window (only inside the completed-toast branch).
    pub show_after_upload_window: bool,
    /// Keep the image in memory for the toast.
    pub keep_image: bool,
    /// Remove an early-copied URL from the clipboard.
    pub clear_early_url_from_clipboard: bool,
    /// Delete the file.
    pub delete_file: bool,
}

/// Stop request first, then errors, else completed.
#[must_use]
pub const fn task_status_for(stop_requested: bool, has_errors: bool) -> TaskStatus {
    // A stop request wins over errors
    if stop_requested {
        TaskStatus::Stopped
    } else if has_errors {
        TaskStatus::Failed
    } else {
        TaskStatus::Completed
    }
}

/// X1: `DeleteFile` only after every requested upload succeeded (the original deletes regardless).
#[must_use]
pub fn should_delete_file_for(
    job: TaskJob,
    after_capture: AfterCaptureTasks,
    use_during_file_upload: bool,
    file_path_exists: bool,
    upload_requested: bool,
    upload_succeeded: bool,
) -> bool {
    // Nothing to delete unless the flag is on and the file is still there
    if !after_capture.contains(AfterCaptureTasks::DELETE_FILE) || !file_path_exists {
        return false;
    }
    // File uploads honour the flag only with the during-file-upload setting
    let applies = job == TaskJob::Job || (job == TaskJob::FileUpload && use_during_file_upload);
    // Other job kinds never delete
    if !applies {
        return false;
    }
    // With an upload in the task, delete only after it succeeded
    !upload_requested || upload_succeeded
}

/// [`should_delete_file_for`] over a completion input.
#[must_use]
pub fn should_delete_file(input: &CompletionInput) -> bool {
    should_delete_file_for(
        input.job,
        input.after_capture,
        input.use_after_capture_tasks_during_file_upload,
        input.file_path_exists,
        input.upload_requested,
        input.upload_succeeded,
    )
}

/// History, recent list, sound, toast and cleanup for a finished task.
#[must_use]
pub fn decide_completion(input: &CompletionInput) -> CompletionDecision {
    // 1. Final status
    let status = task_status_for(input.stop_requested, input.has_errors);
    // 2. What the task produced decides history, recent tasks, sound and toast
    let has_result = !input.result_text.is_empty();
    let save_history = has_result && input.history_save_tasks && (!input.history_check_url || input.has_url);
    let toast_allowed = input.show_toast && !input.suppressed_by_fullscreen;
    // Share jobs complete silently: the shared URL was already known
    let completed_ok = status == TaskStatus::Completed && input.job != TaskJob::ShareUrl && has_result;
    // Failure announces itself; success only with a result
    let sound = if status == TaskStatus::Failed {
        Some(Sound::Error)
    } else if completed_ok {
        Some(Sound::TaskCompleted)
    } else {
        None
    };
    // The toast follows the sound but also needs toasts to be allowed
    let toast = if status == TaskStatus::Failed && toast_allowed {
        Some(Toast::Failed)
    } else if completed_ok && toast_allowed {
        Some(Toast::Completed)
    } else {
        None
    };
    CompletionDecision {
        status,
        save_history,
        add_recent: has_result,
        sound,
        toast,
        // The after-upload window lives inside the completed-toast branch
        show_after_upload_window: completed_ok
            && toast_allowed
            && input.show_after_upload_window
            && input.is_upload_job,
        keep_image: input.show_toast,
        // An early-copied URL must not stay when the task stopped, failed or has no URL
        clear_early_url_from_clipboard: input.url_copied_early
            && (input.stop_requested || input.has_errors || !input.has_url)
            && input.clipboard_holds_text,
        delete_file: should_delete_file(input),
    }
}
