//! Whether a picture that is uploaded runs the image pipeline first, and with which after-capture flags: the decision of the
//! `FileUpload` and `ClipboardUpload` jobs, free of effects (the commands in the parent module start the task this names).
//!
//! Original: `TaskSettings.AdvancedSettings.ProcessImagesDuringFileUpload` and `ProcessImagesDuringClipboardUpload`. Ported
//! from: `$TS upload-tasks-service.ts` (`uploadFile` and `clipboardUpload` read `taskSettings.advancedSettings` and
//! `taskSettings.afterCaptureJob` of the job).

use serde_json::Value;
use sx_pipeline_plan::{decode_after_capture, decode_after_capture_mask};

/// Whether the `AdvancedSettings` member `member` of the task settings (the document's spelling) is on; a member that is
/// missing or not a switch is off, which is the original's default of both `ProcessImages...` members.
pub fn processes_images(task_settings: &Value, member: &str) -> bool {
    task_settings
        .get("AdvancedSettings")
        .and_then(|advanced| advanced.get(member))
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

/// The after-capture flags (`AfterCaptureJob`) of the task settings as a bit mask, written as flag names or as a mask like
/// the capture settings; `None` when the settings have none (the pipeline's own flags then decide).
pub fn after_capture_of(task_settings: &Value) -> Option<u32> {
    // The document spells the flags as text; a mask is accepted like the capture settings accept one
    match task_settings.get("AfterCaptureJob") {
        Some(Value::String(names)) => Some(decode_after_capture(names).bits()),
        Some(Value::Number(mask)) => mask.as_u64().map(|m| decode_after_capture_mask(m).bits()),
        Some(Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_)) | None => None,
    }
}
