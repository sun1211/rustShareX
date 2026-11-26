//! Quick-task presets (menu entries that map to after-capture and after-upload task sets).
//!
//! Original: `QuickTaskInfo`. Ported from: `$TS packages/core/src/features/workflows/quick-tasks.ts`.
use crate::codec::default_value;
use crate::enum_def;
use crate::error::ConfigError;
use sx_sharex_json::Value;

/// The task names a preset runs, in enum declaration order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QuickTaskTasks {
    /// `AfterCaptureTasks` member names.
    pub after_capture: Vec<String>,
    /// `AfterUploadTasks` member names.
    pub after_upload: Vec<String>,
}

/// The single-bit member names of a flags enum that are set in a stored value (text or number).
fn flag_names(enum_name: &str, stored: Option<&Value>) -> Vec<String> {
    // An unknown enum has no names
    let Some(def) = enum_def(enum_name) else {
        // Nothing to decode
        return Vec::new();
    };
    // The stored form is either "A, B" text or a numeric mask
    // Match on the stored form
    let mask: i64 = match stored {
        Some(Value::String(text)) => text
            .split(',')
            .map(str::trim)
            // Unknown names add nothing
            .filter_map(|part| {
                def.members
                    .iter()
                    .position(|member| member.eq_ignore_ascii_case(part))
            })
            .filter_map(|index| def.values.get(index))
            .fold(0, |mask, value| mask | value),
        Some(number @ Value::Number(_)) => number.as_f64().map_or(0, |value| value as i64),
        _ => 0,
    };
    let mut names = Vec::new();
    // Only single-bit members are tasks; None and combinations are skipped
    for (member, value) in def.members.iter().zip(def.values) {
        // Only single-bit members are tasks (the test also skips None and combinations)
        if *value > 0 && value & (value - 1) == 0 && mask & value != 0 {
            names.push((*member).to_owned());
        }
    }
    names
}

/// The member of a preset object.
fn member<'a>(preset: &'a Value, key: &str) -> Option<&'a Value> {
    preset.as_object().and_then(|object| object.get(key))
}

/// The nine original presets (the `QuickTaskPresets` application default).
pub fn default_quick_task_presets() -> Result<Vec<Value>, ConfigError> {
    let config = default_value("ApplicationConfig")?;
    // The list is a member of the default application config
    Ok(member(&config, "QuickTaskPresets")
        .and_then(Value::as_array)
        .map(<[Value]>::to_vec)
        .unwrap_or_default())
}

/// A preset without after-capture tasks is not runnable (original `IsValid`).
pub fn is_quick_task_valid(preset: &Value) -> bool {
    !flag_names("AfterCaptureTasks", member(preset, "AfterCaptureTasks")).is_empty()
}

/// An invalid preset is the menu separator.
pub fn is_quick_task_separator(preset: &Value) -> bool {
    !is_quick_task_valid(preset)
}

/// The tasks of a preset.
pub fn quick_task_tasks(preset: &Value) -> QuickTaskTasks {
    QuickTaskTasks {
        after_capture: flag_names("AfterCaptureTasks", member(preset, "AfterCaptureTasks")),
        after_upload: flag_names("AfterUploadTasks", member(preset, "AfterUploadTasks")),
    }
}

/// The menu label: the preset name, or the after-capture task names when it has none.
pub fn quick_task_label(preset: &Value) -> String {
    // A non-empty name wins
    let name = member(preset, "Name")
        .and_then(Value::as_str)
        .filter(|name| !name.is_empty());
    // Without a name the task names are the label
    match name {
        Some(name) => name.to_owned(),
        None => quick_task_tasks(preset).after_capture.join(", "),
    }
}
