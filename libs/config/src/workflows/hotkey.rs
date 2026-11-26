//! Workflow creation, hotkey bindings and the per-OS default list.
//!
//! Original: `HotkeySettings`, `HotkeyManager.GetDefaultHotkeyList`. Ported from:
//! `$TS packages/core/src/features/workflows/workflows.ts` and `features/hotkeys/{binding,defaults}.ts`.
//! The defaults are data here because `sx-config` may not depend on `hotkeys-model`.
use crate::codec::default_value;
use crate::enum_def;
use crate::error::ConfigError;
use crate::platform::Platform;
use crate::task::create_task_settings;
use sx_sharex_json::{Object, Value};

/// The `InputKey` modifier bits.
const SHIFT: i64 = 65_536;
const CONTROL: i64 = 131_072;
const ALT: i64 = 262_144;
/// The key-code part of an `InputKey` value.
const CODE_MASK: i64 = 65_535;

/// Original `GetDefaultHotkeyList` (job, key, modifiers: c = Ctrl, s = Shift, a = Alt).
const ORIGINAL_DEFAULTS: &[(&str, &str, &str)] = &[
    ("RectangleRegion", "PrintScreen", "c"),
    ("PrintScreen", "PrintScreen", ""),
    ("ActiveWindow", "PrintScreen", "a"),
    ("ScreenRecorder", "PrintScreen", "s"),
    ("ScreenRecorderGIF", "PrintScreen", "cs"),
];

/// X6: macOS has no PrtSc key, so the defaults are Ctrl+Option+1..5.
const MACOS_DEFAULTS: &[(&str, &str, &str)] = &[
    ("RectangleRegion", "D1", "ca"),
    ("PrintScreen", "D2", "ca"),
    ("ActiveWindow", "D3", "ca"),
    ("ScreenRecorder", "D4", "ca"),
    ("ScreenRecorderGIF", "D5", "ca"),
];

/// A key with its modifiers (the key name is the canonical `InputKey` member, empty for no key).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binding {
    /// Canonical `InputKey` member name of the key code, or empty.
    pub key: String,
    /// Control is held.
    pub ctrl: bool,
    /// Shift is held.
    pub shift: bool,
    /// Alt is held.
    pub alt: bool,
    /// The Windows/Command key is held (stored in `HotkeyInfo.Win`, not in the key text).
    pub meta: bool,
}

/// The canonical member name for a key code: the first member of the value, except the preferred names.
fn canonical_key_name(code: i64) -> Option<&'static str> {
    // PrintScreen, PageUp and PageDown win over their aliases (Snapshot, Prior, Next)
    match code {
        44 => return Some("PrintScreen"),
        33 => return Some("PageUp"),
        34 => return Some("PageDown"),
        _ => {}
    }
    let def = enum_def("InputKey")?;
    // Only real key codes (not modifiers or the masks) have a name here
    if code <= 0 || code > CODE_MASK - 1 {
        return None;
    }
    let index = def.values.iter().position(|value| *value == code)?;
    def.members.get(index).copied()
}

/// The key code of a member name (case-insensitive); modifiers, masks and None are not key codes.
fn key_code(name: &str) -> Option<i64> {
    let def = enum_def("InputKey")?;
    let index = def
        .members
        .iter()
        .position(|member| member.eq_ignore_ascii_case(name))?;
    let value = *def.values.get(index)?;
    // KeyCode (65535), the modifiers and None are not keys
    (value > 0 && value < CODE_MASK).then_some(value)
}

/// The binding stored in a `HotkeyInfo` (text like "PrintScreen, Control" or a number, plus `Win`).
pub fn binding_of(info: &Value) -> Binding {
    let object = info.as_object();
    let hotkey = object.and_then(|object| object.get("Hotkey"));
    let meta = object
        .and_then(|object| object.get("Win"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let mut binding = Binding {
        key: String::new(),
        ctrl: false,
        shift: false,
        alt: false,
        meta,
    };
    // Text, number or nothing
    match hotkey {
        // Text: comma-separated member names in any order
        Some(Value::String(text)) => {
            // Each part is a modifier, a key or unknown (ignored)
            for part in text.split(',').map(str::trim) {
                // Modifier names set their flag
                if part.eq_ignore_ascii_case("Shift") {
                    binding.shift = true;
                } else if part.eq_ignore_ascii_case("Control") {
                    binding.ctrl = true;
                } else if part.eq_ignore_ascii_case("Alt") {
                    binding.alt = true;
                } else if let Some(name) = key_code(part).and_then(canonical_key_name) {
                    // The first key wins
                    if binding.key.is_empty() {
                        binding.key = name.to_owned();
                    }
                }
            }
        }
        // Number: low word is the key code, high bits the modifiers
        Some(number @ Value::Number(_)) => {
            let value = number.as_f64().map_or(0, |value| value as i64);
            binding.shift = value & SHIFT != 0;
            binding.ctrl = value & CONTROL != 0;
            binding.alt = value & ALT != 0;
            binding.key = canonical_key_name(value & CODE_MASK)
                .unwrap_or_default()
                .to_owned();
        }
        _ => {}
    }
    binding
}

/// The text of an `InputKey` value in `Enum.ToString` order: key, Shift, Control, Alt ("None" when empty).
pub fn format_input_key(binding: &Binding) -> String {
    let mut parts: Vec<&str> = Vec::new();
    // The key code comes first
    if !binding.key.is_empty() {
        parts.push(&binding.key);
    }
    // Then the modifiers in value order
    if binding.shift {
        parts.push("Shift");
    }
    // Control follows Shift
    if binding.ctrl {
        parts.push("Control");
    }
    // Alt is last
    if binding.alt {
        parts.push("Alt");
    }
    // No part at all is the None value
    if parts.is_empty() {
        return "None".to_owned();
    }
    parts.join(", ")
}

/// The `HotkeyInfo` object of a binding; the Win key travels separately.
pub fn hotkey_info_for(binding: &Binding) -> Value {
    let mut info = Object::new();
    info.insert("Hotkey", Value::from(format_input_key(binding)));
    info.insert("Win", Value::Bool(binding.meta));
    Value::Object(info)
}

/// A workflow that uses every default (original `new HotkeySettings(job, hotkey)`).
pub fn create_workflow(job: &str, binding: Option<&Binding>) -> Result<Value, ConfigError> {
    let mut task = create_task_settings()?;
    // The job lives in the task settings
    if let Some(object) = task.as_object_mut() {
        object.insert("Job", Value::from(job));
    }
    let mut workflow = Object::new();
    // No binding is an empty HotkeyInfo
    let info = match binding {
        Some(binding) => hotkey_info_for(binding),
        None => default_value("HotkeyInfo")?,
    };
    workflow.insert("HotkeyInfo", info);
    workflow.insert("TaskSettings", task);
    Ok(Value::Object(workflow))
}

/// The default workflows of an OS.
pub fn default_workflows(platform: Platform) -> Result<Vec<Value>, ConfigError> {
    // macOS has its own table; Windows and Linux share the original's
    let table = match platform {
        Platform::Macos => MACOS_DEFAULTS,
        Platform::Windows | Platform::Linux => ORIGINAL_DEFAULTS,
    };
    let mut list = Vec::new();
    // One workflow per table row
    for (job, key, modifiers) in table {
        let binding = Binding {
            key: (*key).to_owned(),
            ctrl: modifiers.contains('c'),
            shift: modifiers.contains('s'),
            alt: modifiers.contains('a'),
            meta: false,
        };
        list.push(create_workflow(job, Some(&binding))?);
    }
    Ok(list)
}

/// A `HotkeysConfig` with no workflows.
pub fn create_hotkeys_config() -> Result<Value, ConfigError> {
    default_value("HotkeysConfig")
}

/// A `HotkeysConfig` holding the default workflows of an OS.
pub fn create_default_hotkeys_config(platform: Platform) -> Result<Value, ConfigError> {
    let mut config = create_hotkeys_config()?;
    // Replace the empty list with the OS defaults
    if let Some(object) = config.as_object_mut() {
        object.insert("Hotkeys", Value::Array(default_workflows(platform)?));
    }
    Ok(config)
}

/// The workflows of a `HotkeysConfig` (empty when it has none).
pub fn workflows_of(config: &Value) -> &[Value] {
    config
        .as_object()
        .and_then(|object| object.get("Hotkeys"))
        .and_then(Value::as_array)
        .unwrap_or(&[])
}
