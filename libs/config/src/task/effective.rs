//! Effective task settings: which sections a workflow owns, which come from the application defaults.
//!
//! Original: `TaskSettings.GetSafeTaskSettings`, `SetDefaultSettings`, `Cleanup`, `GetFileDestinationByDataType`.
//! Ported from: `$TS packages/core/src/features/workflows/resolve.ts`.
use crate::codec::default_value;
use crate::error::ConfigError;
use sx_sharex_json::Value;

/// The `UseDefault*` flags (default true); a missing flag counts as true.
const USE_DEFAULT_FLAGS: &[&str] = &[
    "UseDefaultAfterCaptureJob",
    "UseDefaultAfterUploadJob",
    "UseDefaultDestinations",
    "UseDefaultGeneralSettings",
    "UseDefaultImageSettings",
    "UseDefaultCaptureSettings",
    "UseDefaultUploadSettings",
    "UseDefaultActions",
    "UseDefaultToolsSettings",
    "UseDefaultAdvancedSettings",
];

/// The override flags (default false); any of them on makes the workflow "edited".
const OVERRIDE_FLAGS: &[&str] = &[
    "OverrideFTP",
    "OverrideCustomUploader",
    "OverrideScreenshotsFolder",
    "WatchFolderEnabled",
];

/// The seven destination members that `UseDefaultDestinations` copies as one group.
const DESTINATIONS: &[&str] = &[
    "ImageDestination",
    "ImageFileDestination",
    "TextDestination",
    "TextFileDestination",
    "FileDestination",
    "URLShortenerDestination",
    "URLSharingServiceDestination",
];

/// (flag, member) pairs: a section the workflow does not own is taken from the defaults.
const SECTIONS: &[(&str, &str)] = &[
    ("UseDefaultGeneralSettings", "GeneralSettings"),
    ("UseDefaultImageSettings", "ImageSettings"),
    ("UseDefaultCaptureSettings", "CaptureSettings"),
    ("UseDefaultUploadSettings", "UploadSettings"),
    ("UseDefaultToolsSettings", "ToolsSettings"),
    ("UseDefaultAdvancedSettings", "AdvancedSettings"),
    ("UseDefaultActions", "ExternalPrograms"),
];

/// The kind of data a file destination is picked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataType {
    /// An image.
    Image,
    /// Text.
    Text,
    /// Any other file.
    File,
}

/// A fresh `TaskSettings` with every default (a workflow that uses all application defaults).
pub fn create_task_settings() -> Result<Value, ConfigError> {
    default_value("TaskSettings")
}

/// A boolean member, or `fallback` when it is missing or not a boolean.
fn flag(task: &Value, key: &str, fallback: bool) -> bool {
    task.as_object()
        .and_then(|object| object.get(key))
        .and_then(Value::as_bool)
        .unwrap_or(fallback)
}

/// Whether the task overrides nothing (original `IsUsingDefaultSettings`).
pub fn is_using_default_settings(task: &Value) -> bool {
    // Every UseDefault flag must be on (missing = on)
    let all_default = USE_DEFAULT_FLAGS.iter().all(|key| flag(task, key, true));
    // And no override flag may be on (missing = off)
    let no_override = OVERRIDE_FLAGS.iter().all(|key| !flag(task, key, false));
    all_default && no_override
}

/// Copies `key` from `source` into `target` when the source has it.
fn copy_member(target: &mut Value, source: &Value, key: &str) {
    // A missing source member or a non-object target leaves the target alone
    let value = source.as_object().and_then(|object| object.get(key));
    // Both must exist to copy
    if let (Some(object), Some(value)) = (target.as_object_mut(), value) {
        object.insert(key, value.clone());
    }
}

/// A copy of `task` where every part with its `UseDefault*` flag on is replaced by the application's (original
/// `SetDefaultSettings`). The flags themselves stay as stored. Inputs are never changed.
pub fn apply_default_sections(task: &Value, defaults: &Value) -> Value {
    let mut result = task.clone();
    // After-capture and after-upload jobs are copied one by one
    if flag(task, "UseDefaultAfterCaptureJob", true) {
        copy_member(&mut result, defaults, "AfterCaptureJob");
    }
    // Same for the upload job
    if flag(task, "UseDefaultAfterUploadJob", true) {
        copy_member(&mut result, defaults, "AfterUploadJob");
    }
    // The seven destinations are one group
    if flag(task, "UseDefaultDestinations", true) {
        // One copy per destination member
        for key in DESTINATIONS {
            copy_member(&mut result, defaults, key);
        }
    }
    // The sections (and the external programs of the actions switch) are copied whole
    for (use_default, key) in SECTIONS {
        // Only when the flag is on
        if flag(task, use_default, true) {
            copy_member(&mut result, defaults, key);
        }
    }
    result
}

/// The settings a workflow runs with (original `GetSafeTaskSettings`).
pub fn resolve_effective_task_settings(workflow: &Value, defaults: &Value) -> Value {
    // A workflow that overrides nothing runs with the defaults, keeping only its identity
    if is_using_default_settings(workflow) {
        let mut result = defaults.clone();
        // Description and Job identify the workflow, never the defaults
        for key in ["Description", "Job"] {
            copy_member(&mut result, workflow, key);
        }
        // Done: nothing else of the workflow is kept
        return result;
    }
    // Otherwise only the parts that use the defaults are replaced
    apply_default_sections(workflow, defaults)
}

/// A copy to save: sections the workflow does not own are written as null (original `Cleanup`).
pub fn cleanup_for_save(task: &Value) -> Value {
    let mut result = task.clone();
    // A section whose UseDefault flag is on is not saved
    for (use_default, key) in SECTIONS {
        // Only a task object can have members to null (the flag test and the object test are one condition)
        if let (true, Some(object)) = (flag(task, use_default, true), result.as_object_mut()) {
            object.insert(*key, Value::Null);
        }
    }
    result
}

/// The file destination for a kind of data (original `GetFileDestinationByDataType`).
pub fn destination_for_data_type(task: &Value, data_type: DataType) -> Option<&str> {
    // Images and text have their own destination, everything else uses the file one
    let key = match data_type {
        DataType::Image => "ImageFileDestination",
        DataType::Text => "TextFileDestination",
        DataType::File => "FileDestination",
    };
    task.as_object()
        .and_then(|object| object.get(key))
        .and_then(Value::as_str)
}
