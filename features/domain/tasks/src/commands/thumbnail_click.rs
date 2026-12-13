//! The plain click on a thumbnail of the main window: the `Default` action opens the viewer on the shown pictures, the
//! `OpenImageViewer` action opens it on that one picture.
//!
//! Original: `MainWindow.ExecuteThumbnailClick` (`ThumbnailViewClickAction.Default` and `.OpenImageViewer`). Ported from:
//! `$TS packages/core/src/services/task-actions-service.ts` `thumbnailClick` (the viewer is `deps.viewImages`).

use super::{ActionOutput, Launch, launch, some};
use crate::pipeline::is_image_file;
use crate::state::{TasksDeps, TasksState};
use serde_json::json;
use std::path::Path;
use std::sync::Arc;
use sx_contracts::ids::TaskId;
use sx_kernel::{CommandRequest, Ctx};

/// The `Default` click: a picture opens the viewer on the shown pictures, another file opens with the system.
pub const DEFAULT: &str = "thumbnail-default";
/// The `OpenImageViewer` click: the viewer opens on that one picture.
pub const VIEW_IMAGE: &str = "view-image";

/// The file of a task when it is on disk now (a task without a file, or whose file is gone, has none).
fn existing_file(d: &TasksDeps, file_path: &Option<String>) -> Option<String> {
    some(file_path).filter(|path| d.fs.stat(Path::new(path)).is_ok())
}

/// Runs the click `action` on the clicked task (`recs`), with `order` the ids of the tasks as the window shows them.
pub(super) fn run(
    ctx: &mut Ctx,
    d: &Arc<TasksDeps>,
    action: &str,
    (recs, order): (&[crate::model::TaskRecord], &[u64]),
) -> ActionOutput {
    // The clicked task may have left the list meanwhile
    let Some(clicked) = recs.first() else {
        return ActionOutput::no("unknown-task");
    };
    // A task whose file is gone (or that never had one) does nothing: `IsClickable` is false for it
    let Some(file) = existing_file(d, &clicked.file_path) else {
        return ActionOutput::no("not-applicable");
    };
    // A file that is no picture: `Default` hands it to the system, `OpenImageViewer` has nothing to show
    if !is_image_file(&file) {
        // Only the default action opens other files
        if action != DEFAULT {
            return ActionOutput::no("not-applicable");
        }
        launch(ctx, d, Launch::Path(file));
        // The system was asked; nothing else to do for this click
        return ActionOutput::ok();
    }
    // `OpenImageViewer` shows that one picture; `Default` shows every picture of the list that is on disk
    let mut shown = if action == VIEW_IMAGE {
        vec![file.clone()]
    } else {
        shown_pictures(ctx, d, order)
    };
    // Math.Max(0, Array.IndexOf(images, filePath)): the clicked picture is the current one
    let index = shown.iter().position(|path| *path == file);
    // A list that does not hold the clicked picture (a caller that sent no order) shows that picture alone
    if index.is_none() {
        shown = vec![file];
    }
    // The viewer feature opens the session (it drops any file that went away since)
    ctx.enqueue(CommandRequest {
        id: "viewer.open".into(),
        params: json!({ "files": shown, "index": index.unwrap_or(0) }),
    });
    ActionOutput::ok()
}

/// The pictures of the tasks in `order` whose file is on disk, in that order (`ThumbnailItems` filtered by `File.Exists` and
/// `IsImageFile`).
fn shown_pictures(ctx: &mut Ctx, d: &Arc<TasksDeps>, order: &[u64]) -> Vec<String> {
    // Without the task state there are no tasks to list
    let Ok(state) = ctx.read::<TasksState>() else {
        return Vec::new();
    };
    order
        .iter()
        .filter_map(|id| state.queue.get(TaskId(*id)))
        .filter_map(|rec| existing_file(d, &rec.file_path))
        .filter(|path| is_image_file(path))
        .collect()
}
