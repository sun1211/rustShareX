//! Interaction: which answers a paused task accepts (original: `ITaskInteraction`, `$TS` `TaskInteraction`).

use crate::model::{AwaitKind, Decision};

/// True when `decision` is a valid answer to a question of `kind`.
pub fn accepts(kind: AwaitKind, decision: &Decision) -> bool {
    match decision {
        // Yes/no/close fit every question; close stops the task.
        Decision::Accept | Decision::Reject | Decision::Cancel => true,
        // A pick fits the menus and the file-exists prompt.
        Decision::Choice(_) => matches!(
            kind,
            AwaitKind::QuickTask | AwaitKind::AfterCapture | AwaitKind::FileExists
        ),
        // A path only answers the save dialog.
        Decision::Path(_) => kind == AwaitKind::SavePath,
    }
}
