//! Edits of the task settings window: the default task settings of the application, or one workflow's own settings.
//!
//! A workflow shows the effective values (defaults filled in for sections it does not override) but stores only what
//! it owns. Original: `TaskSettings`, `HotkeySettings.TaskSettings`. Ported from: `$TS services/task-settings-editor.ts`.

use super::pages::{Mode, find_control, flag_of_path, pages};
use super::programs::changed_programs;
use super::values::coerce;
use crate::rules;
use sx_settings_model::document_path;
use sx_sharex_json::{Object, Value};

/// What the window edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// The default task settings.
    Default,
    /// The workflow at this position of the list.
    Workflow(usize),
}

/// Why an edit was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// No control of the pages is bound to the path.
    UnknownPath,
    /// The value does not suit the control.
    InvalidValue,
    /// The workflow was removed meanwhile.
    UnknownWorkflow,
    /// The path is inside a section the workflow does not override.
    NotOverridden,
    /// The user declined a new or changed program.
    Declined,
}

/// What an accepted edit changes.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// The default task settings are now this.
    Defaults(Value),
    /// The workflow at `index` has these own task settings now.
    Workflow {
        /// Position in the list.
        index: usize,
        /// The workflow's own task settings.
        task: Value,
    },
}

/// The sections a workflow can override: the flag and the key of the section's data.
const SECTION_DATA: [(&str, &str); 7] = [
    ("UseDefaultGeneralSettings", "GeneralSettings"),
    ("UseDefaultImageSettings", "ImageSettings"),
    ("UseDefaultCaptureSettings", "CaptureSettings"),
    ("UseDefaultUploadSettings", "UploadSettings"),
    ("UseDefaultToolsSettings", "ToolsSettings"),
    ("UseDefaultActions", "ExternalPrograms"),
    ("UseDefaultAdvancedSettings", "AdvancedSettings"),
];

/// The member of an object, or `None` for anything else.
fn child<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value.as_object().and_then(|o| o.get(key))
}

/// The value at a dotted document path.
pub fn read_doc<'a>(root: &'a Value, path: &str) -> Option<&'a Value> {
    let mut node = root;
    // One segment per round
    for segment in path.split('.') {
        node = child(node, segment)?;
    }
    Some(node)
}

/// A copy of `root` with `value` at the dotted path; missing objects on the way are created.
pub fn write_doc(root: &Value, path: &str, value: Value) -> Value {
    let mut copy = root.clone();
    let mut node = &mut copy;
    let segments: Vec<&str> = path.split('.').collect();
    // Walk down, creating an object where there is none
    for (index, segment) in segments.iter().enumerate() {
        // Anything that is not an object is replaced by one
        if node.as_object().is_none() {
            *node = Value::Object(Object::new());
        }
        // Walking is impossible past a non-object
        let Some(object) = node.as_object_mut() else {
            // Keep what was written so far
            return copy;
        };
        // The last segment takes the value
        if index + 1 == segments.len() {
            object.insert(*segment, value);
            return copy;
        }
        // Make sure the next level exists
        if !object.contains_key(segment) {
            object.insert(*segment, Value::Object(Object::new()));
        }
        // The level was just made, so a miss cannot happen
        let Some(next) = object.get_mut(segment) else {
            // Keep what was written so far
            return copy;
        };
        node = next;
    }
    copy
}

/// The settings as the window shows them (workflows: defaults filled in per the `UseDefault*` flags).
pub fn get(target: Target, defaults: &Value, list: &[Value]) -> Option<Value> {
    // Defaults are shown as they are
    match target {
        Target::Default => Some(defaults.clone()),
        Target::Workflow(index) => list.get(index).map(|w| rules::effective(w, defaults)),
    }
}

/// The screen recording options window edits `CaptureSettings.FFmpegOptions` and its members directly; they have no
/// control on the task pages, so they are validated against the option model: a known member with a value of its
/// own type, or the whole object. `None` when the path is not an option path.
fn coerce_ffmpeg(path: &str, value: &Value) -> Option<Result<Value, Refusal>> {
    const OPTIONS: &str = "CaptureSettings.FFmpegOptions";
    // 1. The whole object (Reset options) must be an object
    // The whole object takes only an object
    if path == OPTIONS {
        // Pick the verdict by the value's kind
        return Some(match value {
            Value::Object(_) => Ok(value.clone()),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) => {
                Err(Refusal::InvalidValue)
            }
        });
    }
    // 2. Anything outside the options is not ours
    let member = path.strip_prefix(OPTIONS)?.strip_prefix('.')?;
    let known = sx_config::task::create_task_settings().ok()?;
    let current = read_doc(&known, &format!("{OPTIONS}.{member}"));
    // 3. Only a member of the option model, with a value of the same kind
    let same = matches!(
        (current, value),
        (Some(Value::Bool(_)), Value::Bool(_))
            | (Some(Value::Number(_)), Value::Number(_))
            | (Some(Value::String(_)), Value::String(_))
    );
    // The verdict of the kind check
    Some(if same {
        Ok(value.clone())
    } else {
        Err(Refusal::InvalidValue)
    })
}

/// Applies one edit: only paths bound to a control of the pages, with a value that suits it.
pub fn set(
    target: Target,
    path: &str,
    value: &Value,
    defaults: &Value,
    list: &[Value],
) -> Result<Change, Refusal> {
    let path = document_path(path);
    let all = pages(Mode::Workflow);
    // 1. A path the recording options own, else a control of the pages
    let coerced = match coerce_ffmpeg(&path, value) {
        Some(result) => result?,
        None => {
            let control = find_control(&all, &path).ok_or(Refusal::UnknownPath)?;
            coerce(control, value).ok_or(Refusal::InvalidValue)?
        }
    };
    // 2. Default task settings: write
    let Target::Workflow(index) = target else {
        return Ok(Change::Defaults(write_doc(defaults, &path, coerced)));
    };
    let workflow = list.get(index).ok_or(Refusal::UnknownWorkflow)?;
    let own = rules::task_of(workflow).unwrap_or(defaults).clone();
    let mut next = write_doc(&own, &path, coerced.clone());
    // 3. Switching a section to "override" starts from a copy of the defaults so its controls have values
    let section = SECTION_DATA.iter().find(|(flag, _)| *flag == path);
    // Overriding with no section data yet: copy the defaults
    if let Some((_, key)) = section
        && coerced.as_bool() == Some(false)
        && read_doc(&own, key).is_none()
        && let Some(base) = read_doc(defaults, key)
    {
        next = write_doc(&next, key, base.clone());
    }
    // 4. A value inside a section the workflow does not override is refused (the window greys those controls)
    let inherited =
        flag_of_path(&path).is_some_and(|flag| read_doc(&own, flag).and_then(Value::as_bool) == Some(true));
    // Edits inside an inherited section are refused
    if inherited {
        return Err(Refusal::NotOverridden);
    }
    Ok(Change::Workflow { index, task: next })
}

/// `set` for values that came from a window: a change to the actions list that adds a program or changes the program or
/// arguments of an entry needs the user's confirmation first, so a compromised renderer cannot plant a command
/// (review RF-24). `confirm` is asked with the new or changed entries.
pub fn set_checked(
    target: Target,
    path: &str,
    value: &Value,
    defaults: &Value,
    list: &[Value],
    confirm: &mut dyn FnMut(&[Value]) -> bool,
) -> Result<Change, Refusal> {
    // 1. Only the actions list can run programs; every other path is as safe as `set`
    let Value::Array(next) = value else {
        return set(target, path, value, defaults, list);
    };
    // Any other path is as safe as `set`
    if document_path(path) != "ExternalPrograms" {
        return set(target, path, value, defaults, list);
    }
    // 2. Compare with what is stored now (the workflow's effective list or the default one)
    let current = get(target, defaults, list)
        .and_then(|task| child(&task, "ExternalPrograms").cloned())
        .unwrap_or(Value::Array(Vec::new()));
    let previous = current.as_array().unwrap_or(&[]);
    let changed = changed_programs(previous, next);
    // Reordering, enabling or removing entries runs nothing new
    if changed.is_empty() {
        return set(target, path, value, defaults, list);
    }
    // 3. A new or changed program is only saved when the user approves it
    if !confirm(&changed) {
        return Err(Refusal::Declined);
    }
    set(target, path, value, defaults, list)
}
