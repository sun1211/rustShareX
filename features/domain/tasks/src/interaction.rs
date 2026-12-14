//! Interaction: which answers a paused task accepts (original: `ITaskInteraction`, `$TS` `TaskInteraction`).

use crate::model::{AwaitKind, Decision};

/// True when `decision` is a valid answer to a question of `kind`.
pub fn accepts(kind: AwaitKind, decision: &Decision) -> bool {
    match decision {
        // Yes/no/close fit every question; close stops the task.
        Decision::Accept | Decision::Reject | Decision::Cancel => true,
        // A pick fits the menus, the before-upload window (its destination) and the file-exists prompt.
        Decision::Choice(_) => matches!(
            kind,
            AwaitKind::QuickTask
                | AwaitKind::AfterCapture
                | AwaitKind::BeforeUpload
                | AwaitKind::EffectsChoice
                | AwaitKind::FileExists
        ),
        // A path answers the save dialog and the file-exists prompt (its "use a new name").
        Decision::Path(_) => matches!(kind, AwaitKind::SavePath | AwaitKind::FileExists),
    }
}
