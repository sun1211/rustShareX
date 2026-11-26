//! Interactive pre-task steps (`$ORIG UploadManager.RunImageTask`, quick-task menu, after-capture window; flow 06 §1).

use sx_contracts::flags::{AfterCaptureTasks, AfterUploadTasks};

use crate::flags::{decode_after_capture, decode_after_upload};

/// The flag sets and file name of one run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunSettings {
    /// After-capture flags.
    pub after_capture: AfterCaptureTasks,
    /// After-upload flags.
    pub after_upload: AfterUploadTasks,
    /// A custom file name.
    pub file_name: Option<String>,
}

/// A quick-task preset in its stored text form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuickTaskInfo {
    /// Display name.
    pub name: Option<String>,
    /// After-capture flags as text.
    pub after_capture_tasks: String,
    /// After-upload flags as text.
    pub after_upload_tasks: String,
}

/// A preset replaces both sets for this run only.
#[must_use]
pub fn apply_quick_task(current: &RunSettings, preset: &QuickTaskInfo) -> RunSettings {
    RunSettings {
        after_capture: decode_after_capture(&preset.after_capture_tasks),
        after_upload: decode_after_upload(&preset.after_upload_tasks),
        file_name: current.file_name.clone(),
    }
}

/// Which interactive flags to drop on re-entry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MenuFlagSkips {
    /// Drop `ShowQuickTaskMenu`.
    pub skip_quick_task_menu: bool,
    /// Drop `ShowAfterCaptureWindow`.
    pub skip_after_capture_window: bool,
}

/// The menu and the window each show once per capture.
#[must_use]
pub fn without_menu_flags(flags: AfterCaptureTasks, skips: MenuFlagSkips) -> AfterCaptureTasks {
    let mut out = flags;
    // Re-entry after the menu must not show it again
    if skips.skip_quick_task_menu {
        out.remove(AfterCaptureTasks::SHOW_QUICK_TASK_MENU);
    }
    // The window shows once as well
    if skips.skip_after_capture_window {
        out.remove(AfterCaptureTasks::SHOW_AFTER_CAPTURE_WINDOW);
    }
    out
}

/// What the user did in the after-capture window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AfterCaptureWindowAction {
    /// Continue with the window's choices.
    Continue {
        /// File name.
        file_name: String,
        /// Chosen after-capture flags.
        after_capture: AfterCaptureTasks,
        /// Chosen after-upload flags.
        after_upload: AfterUploadTasks,
    },
    /// Copy button: after-capture becomes the clipboard copy only.
    Copy {
        /// File name.
        file_name: String,
    },
    /// Abort the task.
    Cancel,
}

/// Cancel aborts (`None`); Copy narrows to a clipboard copy; Continue takes the window's choices.
#[must_use]
pub fn apply_after_capture_window(
    current: &RunSettings,
    action: AfterCaptureWindowAction,
) -> Option<RunSettings> {
    // One answer per button
    match action {
        AfterCaptureWindowAction::Cancel => None,
        AfterCaptureWindowAction::Copy { file_name } => Some(RunSettings {
            after_capture: AfterCaptureTasks::COPY_IMAGE_TO_CLIPBOARD,
            after_upload: current.after_upload,
            file_name: Some(file_name),
        }),
        AfterCaptureWindowAction::Continue {
            file_name,
            after_capture,
            after_upload,
        } => Some(RunSettings {
            after_capture,
            after_upload,
            file_name: Some(file_name),
        }),
    }
}

/// The edit box applies only when it differs from the generated name.
#[must_use]
pub fn custom_file_name(generated: &str, edited: &str) -> Option<String> {
    // An empty or unchanged name keeps the generated one
    if edited.is_empty() || edited == generated {
        return None;
    }
    Some(edited.to_string())
}
