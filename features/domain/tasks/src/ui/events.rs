//! What the user answered and the `tasks.answer` request it becomes.
//!
//! Drawing returns an [`Answer`]; [`answer_intent`] turns it into a shell intent, so the frame stays "read, draw,
//! report".

use super::logic::{COPY_ONLY, dir_of};
use super::model::{AfterCaptureAnswer, FileExistsChoice, UploadConfirmKind};
use crate::model::Decision;
use crate::policy::SKIP_UPLOAD;
use serde_json::json;
use sx_contracts::origin::Origin;
use sx_kernel::Request;
use sx_shell::intents::Intent;

/// One thing a dialog answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// Quick task menu: Continue with the settings as they are.
    QuickContinue,
    /// Quick task menu: the preset at this index.
    QuickPreset(usize),
    /// After capture: Continue or Copy.
    AfterCapture(AfterCaptureAnswer),
    /// File exists: one of the three cards.
    FileExists(FileExistsChoice),
    /// Image effects choice: the preset index.
    Effects(usize),
    /// Before upload: the destination id.
    BeforeUpload(String),
    /// Upload confirmation.
    Confirm {
        /// Upload anyway.
        proceed: bool,
        /// The "don't show again" box was checked.
        dont_show_again: bool,
    },
    /// Cancel, Esc or close: the task stops.
    Cancel,
    /// The preview's context menu copies this picture.
    CopyPreview(String),
}

/// True when `answer` decides the question (the window is done); copying the preview picture only does something.
pub fn is_decision(answer: &Answer) -> bool {
    // A copy of the preview leaves the question open
    !matches!(answer, Answer::CopyPreview(_))
}

/// The task decision `answer` stands for; `dir` is the folder of the taken path (file-exists renames).
pub fn decision_of(answer: &Answer, dir: &str) -> Option<Decision> {
    match answer {
        Answer::QuickContinue => Some(Decision::Choice("continue".to_owned())),
        Answer::QuickPreset(i) => Some(Decision::Choice(format!("preset:{i}"))),
        Answer::AfterCapture(a) => Some(Decision::Choice(after_capture_json(a))),
        Answer::FileExists(choice) => Some(file_exists_decision(choice, dir)),
        Answer::Effects(i) => Some(Decision::Choice(format!("effects:{i}"))),
        Answer::BeforeUpload(id) => Some(Decision::Choice(format!("destination:{id}"))),
        // The queue has no field for "don't show again"; proceeding is the answer
        Answer::Confirm { proceed, .. } => Some(confirm_decision(*proceed)),
        Answer::Cancel => Some(Decision::Cancel),
        // Copying a preview is not an answer
        Answer::CopyPreview(_) => None,
    }
}

/// The JSON text of an after-capture answer.
fn after_capture_json(a: &AfterCaptureAnswer) -> String {
    json!({
        "fileName": a.file_name,
        "afterCapture": a.after_capture,
        "afterUpload": a.after_upload,
        "destination": a.destination,
    })
    .to_string()
}

/// The decision of a file-exists card.
fn file_exists_decision(choice: &FileExistsChoice, dir: &str) -> Decision {
    match choice {
        // A rename answers with the full new path
        FileExistsChoice::Rename(name) => Decision::Path(format!("{dir}{name}")),
        FileExistsChoice::Overwrite => Decision::Choice("overwrite".to_owned()),
        FileExistsChoice::Unique => Decision::Choice("unique".to_owned()),
    }
}

/// The decision of a confirmation.
fn confirm_decision(proceed: bool) -> Decision {
    match proceed {
        true => Decision::Accept,
        false => Decision::Reject,
    }
}

/// The request that carries `answer` for `task`; `path` is the taken path of a file-exists question.
pub fn answer_intent(task: u64, path: &str, answer: &Answer) -> Option<Intent> {
    // A copy of the preview picture is its own request
    if let Answer::CopyPreview(file) = answer {
        return Some(Intent::Run(
            Request::new("clipboard.copy_image", Origin::Ui).params(json!({ "filePath": file })),
        ));
    }
    let decision = decision_of(answer, &dir_of(path))?;
    Some(Intent::Run(
        Request::new("tasks.answer", Origin::Ui).params(json!({ "task": task, "decision": decision })),
    ))
}

/// The request that answers the before-upload window's Cancel (button, Esc or close): it skips the upload and the task
/// completes without a URL, where Cancel in any other window stops the task.
pub fn skip_upload_intent(task: u64) -> Intent {
    Intent::Run(
        Request::new("tasks.answer", Origin::Ui)
            .params(json!({ "task": task, "decision": Decision::Choice(SKIP_UPLOAD.to_owned()) })),
    )
}

/// The request that saves the ticked "Don't show this message again" of a confirmation, whatever the answer was: the
/// large-file warning goes to 0 and the multi-file warning goes off (`$TS` `upload-service.ts` and
/// `upload-tasks-service.ts`); `None` when the box is not ticked.
pub fn dont_show_intent(kind: UploadConfirmKind, answer: &Answer) -> Option<Intent> {
    // Only a ticked box saves anything
    let Answer::Confirm {
        dont_show_again: true,
        ..
    } = answer
    else {
        // The box is off: nothing to save
        return None;
    };
    // The setting each question owns, and the value that switches it off
    let (path, value) = match kind {
        UploadConfirmKind::LargeFile => ("ShowLargeFileSizeWarning", json!(0)),
        UploadConfirmKind::MultiUpload => ("ShowMultiUploadWarning", json!(false)),
    };
    Some(Intent::Run(Request::new("settings.set", Origin::Ui).params(
        json!({ "section": "application", "path": path, "value": value }),
    )))
}

/// The after-capture answer for Copy: this run only copies the picture.
pub fn copy_only(mut answer: AfterCaptureAnswer) -> AfterCaptureAnswer {
    answer.after_capture = COPY_ONLY.to_owned();
    answer
}
