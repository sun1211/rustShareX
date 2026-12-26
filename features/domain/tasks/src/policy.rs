//! Persist-before-risk policy (convention §11.4, invariant I16): a capture that lives only in memory reaches the
//! disk before any step that can upload, run programs or edit it.
//!
//! Original: none (the original saves before uploading by task order). Ported from: `$TS` `persist-recovery` step.

use crate::model::StepSpec;

/// Step kind that writes the capture into the recovery folder.
pub const PERSIST_STEP: &str = "persist-recovery";

/// Steps that leave the capture's safe path: after them a crash or failure could lose the pixels.
const RISKY: [&str; 7] = [
    "upload",
    "run-actions",
    "ocr",
    "annotate",
    "beautify",
    "scan-qr-code",
    "analyze-image",
];

/// Step kind of the quick task menu, the first question of an image run.
pub const QUICK_TASK_STEP: &str = "quick-task";

/// Step kind of the after-capture window.
pub const AFTER_CAPTURE_STEP: &str = "after-capture-window";

/// The answer of the before-upload window that skips the upload: the task completes without one and expects no URL
/// (S-PIPE-02 Cancel; `$TS` completes the task, it does not stop it).
pub const SKIP_UPLOAD: &str = "skip-upload";

/// Step kind of the multi-file question (S-PIPE-06), the first step of the file that leads a batch of more than ten uploads.
pub const MULTI_UPLOAD_STEP: &str = "confirm-multi-upload";

/// Steps that put the capture on the disk. `save-with-dialog` is not one of them: the user may cancel it. The persist step does
/// nothing when the dialog did save a file.
const SAVING: [&str; 2] = ["save-file", PERSIST_STEP];

/// True for a step kind that must not run before the capture is on the disk.
pub fn is_risky(kind: &str) -> bool {
    RISKY.contains(&kind)
}

/// Inserts the persist step before the first risky step of a volatile task, unless a saving step already precedes it.
pub fn ensure_persisted(steps: Vec<StepSpec>, volatile: bool) -> Vec<StepSpec> {
    // Data already on disk needs no extra step.
    if !volatile {
        return steps;
    }
    let mut out = Vec::with_capacity(steps.len() + 1);
    let mut saved = false;
    // Walk the steps in order, remembering whether something saved the capture yet.
    for step in steps {
        // A saving step makes every later risky step safe.
        if SAVING.contains(&step.kind.as_str()) {
            saved = true;
        } else if !saved && is_risky(&step.kind) {
            // First risky step with nothing saved before it: persist first.
            out.push(StepSpec::new(PERSIST_STEP));
            saved = true;
        }
        out.push(step);
    }
    out
}

/// The runtime guard: may a step of `kind` run now? Refuses a risky step while the data is only in memory.
pub fn may_run(kind: &str, volatile: bool, persisted: bool, has_file: bool) -> bool {
    // Only risky steps are guarded.
    if !is_risky(kind) {
        return true;
    }
    // Safe once the data is on the disk by any route.
    !volatile || persisted || has_file
}

/// True for the questions in front of a task's work: cancelling one drops the task as if the capture never ran, because
/// nothing of it was accepted yet (the original returns from `RunImageTask` without creating a task, and from
/// `UploadFile(files)` without creating any of the files' tasks).
pub fn drops_on_cancel(kind: &str) -> bool {
    kind == QUICK_TASK_STEP || kind == AFTER_CAPTURE_STEP || kind == MULTI_UPLOAD_STEP
}
