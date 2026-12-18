//! Labelled deviations of this build from the original's factory settings (`docs/flow/README.md`, X17).
//!
//! Original: `TaskSettingsUpload.NameFormatPattern` (`%ra{10}`) and `NameFormatPatternActiveWindow` (`%pn_%ra{10}`).
//! Ported from: none; the owner asked for screenshots named by date and time. The oracle corpus pins the original's
//! factory defaults (`default_value`), so the change is a separate step applied to a loaded document, never to the
//! schema tables.

use sx_sharex_json::Value;

/// The original's factory `NameFormatPattern`: ten random letters and digits.
const FACTORY_NAME_PATTERN: &str = "%ra{10}";
/// The original's factory `NameFormatPatternActiveWindow`: the process name and ten random letters and digits.
const FACTORY_NAME_PATTERN_ACTIVE_WINDOW: &str = "%pn_%ra{10}";
/// X17: the name of a screenshot is its date and time down to the millisecond as one number (`20261218143005123`), for a
/// window capture too; two captures never share a name.
pub const DATE_TIME_NAME_PATTERN: &str = "%y%mo%d%h%mi%s%ms";

/// Replaces the member `key` of `upload` with the date-time pattern while it still holds the factory value `factory`.
fn replace_factory_pattern(upload: &mut Value, key: &str, factory: &str) {
    // Only an object has members to replace
    let Some(object) = upload.as_object_mut() else {
        return;
    };
    let is_factory = object.get(key).and_then(Value::as_str) == Some(factory);
    // A value the user wrote (or a missing or non-text member) stays as it is
    if is_factory {
        object.insert(key, Value::from(DATE_TIME_NAME_PATTERN));
    }
}

/// X17 for one `TaskSettings` object: each name pattern that still holds the original's factory value becomes the
/// date-time pattern; a pattern the user wrote is never touched.
pub fn apply_name_patterns(task: &mut Value) {
    // A task settings value that is not an object (a workflow without its own settings) has no patterns
    let Some(upload) = task
        .as_object_mut()
        .and_then(|object| object.get_mut("UploadSettings"))
    else {
        // Nothing to upgrade
        return;
    };
    // The two patterns are independent: one custom pattern does not keep the other one at its factory value
    replace_factory_pattern(upload, "NameFormatPattern", FACTORY_NAME_PATTERN);
    replace_factory_pattern(
        upload,
        "NameFormatPatternActiveWindow",
        FACTORY_NAME_PATTERN_ACTIVE_WINDOW,
    );
}

/// X17 for a normalised `ApplicationConfig`: its default task settings.
pub fn apply_application_deviations(config: &mut Value) {
    // A document that is not an object, or has no default task settings, has nothing to change
    let Some(task) = config
        .as_object_mut()
        .and_then(|object| object.get_mut("DefaultTaskSettings"))
    else {
        // Nothing to change
        return;
    };
    apply_name_patterns(task);
}

/// X17 for a normalised `HotkeysConfig`: the task settings of every workflow, so a hotkey capture is named like a menu one.
pub fn apply_hotkeys_deviations(config: &mut Value) {
    // A file without a workflow list has nothing to change
    let Some(Value::Array(workflows)) = config
        .as_object_mut()
        .and_then(|object| object.get_mut("Hotkeys"))
    else {
        // Nothing to change
        return;
    };
    // Each workflow carries its own task settings
    for workflow in workflows {
        // A workflow without task settings (null) has no patterns
        if let Some(task) = workflow
            .as_object_mut()
            .and_then(|object| object.get_mut("TaskSettings"))
        {
            apply_name_patterns(task);
        }
    }
}
