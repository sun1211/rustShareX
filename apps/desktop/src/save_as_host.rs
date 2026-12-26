//! The save dialog of "Save image to file as..." (F-PIPE-09, flow 06 row 9).
//!
//! Original: `TaskHelpers.SaveImageToFileWithDialog`. The dialog starts at the last save folder, else in the folder the picture would be
//! saved in, offers the picture's extension and is asked once; a cancel skips the save.

use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_feature_tasks::{AwaitKind, TaskState, TasksState};
use sx_kernel::Request;
use sx_platform::dialogs::{Dialogs, FileDialogOptions};

/// What the dialog shows for the picture that would be saved as `suggested`.
fn options(suggested: &str, last_folder: Option<&Path>) -> FileDialogOptions {
    let suggested = Path::new(suggested);
    // An empty part is left out, so the system picks its own default
    let text = |part: Option<&std::ffi::OsStr>| part.map(|p| p.to_string_lossy().into_owned());
    FileDialogOptions {
        title: "Save image".to_owned(),
        directory: last_folder.or_else(|| suggested.parent()).map(Path::to_path_buf),
        extensions: text(suggested.extension()).into_iter().collect(),
        file_name: text(suggested.file_name()),
    }
}

/// Every frame: shows the save dialog for a task that waits for a path and answers the task with what the user chose.
pub fn frame_hook(dialogs: Arc<dyn Dialogs>) -> crate::app::FrameHook {
    // Where the last picture was saved with the dialog, for as long as the app runs
    let mut last_folder: Option<PathBuf> = None;
    // The task whose answer was refused last: it is not asked again every frame
    let mut refused = None;
    Box::new(move |dispatcher| {
        let view = dispatcher.view();
        // One dialog a frame: it blocks until the user answers
        let waiting = view.get::<TasksState>().and_then(|state| {
            state
                .queue
                .records
                .iter()
                .find(|r| r.state == TaskState::AwaitingUser(AwaitKind::SavePath) && Some(r.id) != refused)
                .map(|r| (r.id, r.question.clone().unwrap_or_else(|| r.file_name.clone())))
        });
        // Nothing waits for a path
        let Some((task, suggested)) = waiting else { return };
        // A failed dialog is a cancel, like the save dialogs of the tools
        let chosen = dialogs
            .save_file(&options(&suggested, last_folder.as_deref()))
            .ok()
            .flatten();
        // A cancel skips the save and the task goes on
        let decision = chosen.as_ref().map_or_else(
            || json!("reject"),
            |path| json!({ "path": path.to_string_lossy() }),
        );
        let answer =
            Request::new("tasks.answer", Origin::Ui).params(json!({ "task": task.0, "decision": decision }));
        // A refused answer leaves the task waiting; the log has the detail
        if dispatcher.dispatch(answer).is_err() {
            refused = Some(task);
        }
        // The next dialog starts where this picture went
        if let Some(folder) = chosen.as_deref().and_then(Path::parent) {
            last_folder = Some(folder.to_path_buf());
        }
    })
}
