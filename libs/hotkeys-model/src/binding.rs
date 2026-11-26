//! A hotkey as the original stores it: an `InputKey` main key plus Shift/Control/Alt bits and a separate Win flag.
//!
//! Original: `HotkeyInfo`, `InputKey`. Ported from: `$TS packages/core/src/features/hotkeys/binding.ts`.
use crate::keys::{INPUT_KEY_ALT, INPUT_KEY_CODE_MASK, INPUT_KEY_CONTROL, INPUT_KEY_SHIFT};
use crate::keys::{key_code_of, key_name_of};

/// The modifier keys of a hotkey.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct HotkeyModifiers {
    /// Control.
    pub ctrl: bool,
    /// Shift.
    pub shift: bool,
    /// Alt (Option on macOS).
    pub alt: bool,
    /// Win key / Cmd / Super: stored in the original as `HotkeyInfo.Win`, not in the `InputKey` flags.
    pub meta: bool,
}

/// No modifier pressed.
pub const NO_MODIFIERS: HotkeyModifiers = HotkeyModifiers {
    ctrl: false,
    shift: false,
    alt: false,
    meta: false,
};

/// A hotkey: the `InputKey` member name of the main key ("PrintScreen", "A", "D1", "F5"), empty when unset.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct HotkeyBinding {
    /// `InputKey` member name of the main key; empty when unset.
    pub key: String,
    /// The modifiers held with it.
    pub modifiers: HotkeyModifiers,
}

impl HotkeyBinding {
    /// A binding from a key name and modifiers.
    pub fn new(key: &str, modifiers: HotkeyModifiers) -> Self {
        Self {
            key: key.to_owned(),
            modifiers,
        }
    }
}

/// Keys that are only modifiers: they cannot be a hotkey on their own (Original: `HotkeyInfo.IsOnlyModifiers`).
const MODIFIER_KEYS: &[&str] = &["ControlKey", "ShiftKey", "Menu"];

/// A binding with a main key that is not a bare modifier.
pub fn is_valid_binding(binding: &HotkeyBinding) -> bool {
    // An unset key or a bare modifier cannot be registered
    !binding.key.is_empty() && !MODIFIER_KEYS.contains(&binding.key.as_str())
}

/// Decodes the numeric `InputKey`: low word = virtual-key code, high bits = Shift/Control/Alt.
pub fn binding_from_input_key(value: u32, win: bool) -> HotkeyBinding {
    HotkeyBinding {
        // An unknown code leaves the key unset
        key: key_name_of(value & INPUT_KEY_CODE_MASK)
            .unwrap_or_default()
            .to_owned(),
        modifiers: HotkeyModifiers {
            ctrl: value & INPUT_KEY_CONTROL != 0,
            shift: value & INPUT_KEY_SHIFT != 0,
            alt: value & INPUT_KEY_ALT != 0,
            meta: win,
        },
    }
}

/// The numeric `InputKey` of a binding (the Win flag is not part of it).
pub fn input_key_from_binding(binding: &HotkeyBinding) -> u32 {
    // The key code (0 when unset) with one bit per modifier
    let mut value = key_code_of(&binding.key).unwrap_or(0);
    // Control bit
    if binding.modifiers.ctrl {
        value |= INPUT_KEY_CONTROL;
    }
    // Shift bit
    if binding.modifiers.shift {
        value |= INPUT_KEY_SHIFT;
    }
    // Alt bit
    if binding.modifiers.alt {
        value |= INPUT_KEY_ALT;
    }
    value
}

/// Parses the settings form: Newtonsoft writes the enum as flag names ("PrintScreen, Control"). Unknown names are
/// ignored so a newer file does not crash an older reader.
pub fn parse_input_key(value: &str, win: bool) -> HotkeyBinding {
    let mut code: u32 = 0;
    let mut mask: u32 = 0;
    // Each comma-separated part is a modifier name or the key name
    for part in value.split(',') {
        let name = part.trim();
        // "None" and empty parts carry nothing
        if name.is_empty() || name == "None" {
            continue;
        }
        // Modifiers are bits of the mask; any other name is the key (last known one wins)
        match name {
            "Control" => mask |= INPUT_KEY_CONTROL,
            "Shift" => mask |= INPUT_KEY_SHIFT,
            "Alt" => mask |= INPUT_KEY_ALT,
            _ => code = key_code_of(name).unwrap_or(code),
        }
    }
    binding_from_input_key(code | mask, win)
}

/// Flag-name form as `Enum.ToString` writes it: ascending numeric value, so the key code precedes the modifiers.
pub fn format_input_key(binding: &HotkeyBinding) -> String {
    let mut parts: Vec<&str> = Vec::new();
    let code = key_code_of(&binding.key).unwrap_or(0);
    // Key code first, then the modifiers in enum order: Shift (0x10000), Control (0x20000), Alt (0x40000)
    // The key name when one is set
    if code != 0 {
        parts.push(key_name_of(code).unwrap_or(binding.key.as_str()));
    }
    // Then the modifiers in the order Shift, Control, Alt
    if binding.modifiers.shift {
        parts.push("Shift");
    }
    // Control
    if binding.modifiers.ctrl {
        parts.push("Control");
    }
    // Alt
    if binding.modifiers.alt {
        parts.push("Alt");
    }
    // Nothing set is the enum's zero value
    if parts.is_empty() {
        return "None".to_owned();
    }
    parts.join(", ")
}
