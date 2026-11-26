//! Electron-style accelerator strings, per-OS labels and `global-hotkey` key codes.
//!
//! Ported from: `$TS packages/core/src/features/hotkeys/accelerator.ts`. The `global_hotkey_code` conversion is the
//! card's own step (R2-15 Steps 1), not a `$TS` function.
use crate::binding::{HotkeyBinding, HotkeyModifiers, is_valid_binding};
use crate::keys::{INPUT_KEYS, key_code_of, key_name_of};
use crate::recorder::{SPECIAL_CODES, function_key_number};

/// The OS family a label or default list is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HotkeyPlatform {
    /// Windows.
    Windows,
    /// macOS.
    Macos,
    /// Linux.
    Linux,
}

/// `InputKey` name → accelerator key for the named keys; letters, digits, F-keys and numpad digits follow rules.
const SPECIAL: &[(&str, &str)] = &[
    ("Back", "Backspace"),
    ("Return", "Enter"),
    ("Escape", "Esc"),
    ("Space", "Space"),
    ("Tab", "Tab"),
    ("PageUp", "PageUp"),
    ("PageDown", "PageDown"),
    ("End", "End"),
    ("Home", "Home"),
    ("Left", "Left"),
    ("Up", "Up"),
    ("Right", "Right"),
    ("Down", "Down"),
    ("Insert", "Insert"),
    ("Delete", "Delete"),
    ("PrintScreen", "PrintScreen"),
    ("CapsLock", "Capslock"),
    ("NumLock", "Numlock"),
    ("Scroll", "Scrolllock"),
    ("Multiply", "nummult"),
    ("Add", "numadd"),
    ("Subtract", "numsub"),
    ("Decimal", "numdec"),
    ("Divide", "numdiv"),
    ("Oem1", ";"),
    ("Oemplus", "="),
    ("Oemcomma", ","),
    ("OemMinus", "-"),
    ("OemPeriod", "."),
    ("OemQuestion", "/"),
    ("Oem3", "`"),
    ("OemOpenBrackets", "["),
    ("Oem5", "\\"),
    ("OemCloseBrackets", "]"),
    ("Oem7", "'"),
    ("VolumeMute", "VolumeMute"),
    ("VolumeDown", "VolumeDown"),
    ("VolumeUp", "VolumeUp"),
    ("MediaNextTrack", "MediaNextTrack"),
    ("MediaPreviousTrack", "MediaPreviousTrack"),
    ("MediaStop", "MediaStop"),
    ("MediaPlayPause", "MediaPlayPause"),
];

/// The canonical `InputKey` name of a key (aliases collapse to the first name with the same code).
fn canonical_key(key: &str) -> &str {
    key_code_of(key).and_then(key_name_of).unwrap_or(key)
}

/// The digit of `name` when it is `prefix` plus one ASCII digit.
fn digit_suffix(name: &str, prefix: &str) -> Option<char> {
    let mut chars = name.strip_prefix(prefix)?.chars();
    match (chars.next(), chars.next()) {
        (Some(d), None) if d.is_ascii_digit() => Some(d),
        _ => None,
    }
}

/// The accelerator spelling of a key; `None` when an accelerator cannot express it.
fn accelerator_key(key: &str) -> Option<String> {
    // 1. Normalise aliases (Return/Enter, Snapshot/PrintScreen) to the canonical InputKey name
    let canonical = canonical_key(key);
    // 2. Named keys come from the table
    if let Some((_, spelled)) = SPECIAL.iter().find(|(name, _)| *name == canonical) {
        return Some((*spelled).to_owned());
    }
    // 3. Letters A-Z are their own accelerator
    let mut chars = canonical.chars();
    // A single uppercase character is a letter key
    if let (Some(c), None) = (chars.next(), chars.next())
        && c.is_ascii_uppercase()
    {
        // The letter itself
        return Some(c.to_string());
    }
    // 4. Digit keys D0..D9 → "0".."9"
    if let Some(d) = digit_suffix(canonical, "D") {
        return Some(d.to_string());
    }
    // 5. F1..F24
    if function_key_number(canonical).is_some() {
        return Some(canonical.to_owned());
    }
    // 6. NumPad0..9 → "num0".."num9"
    digit_suffix(canonical, "NumPad").map(|d| format!("num{d}"))
}

/// Accelerator string ("Control+Shift+PrintScreen"); `None` when the key cannot be registered.
pub fn to_accelerator(binding: &HotkeyBinding) -> Option<String> {
    // Modifier-only or empty bindings cannot be registered
    if !is_valid_binding(binding) {
        return None;
    }
    // The key has no accelerator spelling → not expressible
    let key = accelerator_key(&binding.key)?;
    // Fixed modifier order so equal bindings give equal strings
    let mut parts: Vec<String> = Vec::new();
    // Ctrl first
    if binding.modifiers.ctrl {
        parts.push("Control".to_owned());
    }
    // then Shift
    if binding.modifiers.shift {
        parts.push("Shift".to_owned());
    }
    // then Alt
    if binding.modifiers.alt {
        parts.push("Alt".to_owned());
    }
    // then the Windows/Command key
    if binding.modifiers.meta {
        parts.push("Super".to_owned());
    }
    parts.push(key);
    Some(parts.join("+"))
}

/// The `InputKey` name of an accelerator key (lower-case, first alias wins).
fn key_from_accelerator_key(lower: &str) -> Option<String> {
    // Walk the key table in order so the first alias with this spelling wins
    INPUT_KEYS
        .iter()
        .find(|(name, _)| accelerator_key(name).is_some_and(|k| k.to_lowercase() == lower))
        .map(|(name, _)| canonical_key(name).to_owned())
}

/// The binding of an accelerator string; `None` when a part is not a modifier or a known key.
pub fn from_accelerator(accelerator: &str) -> Option<HotkeyBinding> {
    let mut modifiers = HotkeyModifiers::default();
    let mut key: Option<String> = None;
    // Each part is a modifier alias or the key; the last non-modifier part is the key
    for part in accelerator.split('+') {
        // Modifier aliases set a flag; anything else is the key
        match part.trim().to_lowercase().as_str() {
            "control" | "ctrl" | "commandorcontrol" | "cmdorctrl" => modifiers.ctrl = true,
            "shift" => modifiers.shift = true,
            "alt" | "option" => modifiers.alt = true,
            "super" | "meta" | "command" | "cmd" => modifiers.meta = true,
            // Any other part replaces the key (an unknown one clears it)
            other => key = key_from_accelerator_key(other),
        }
    }
    key.map(|key| HotkeyBinding { key, modifiers })
}

/// Human-readable label per OS: "Ctrl + Shift + PrtSc" on Windows/Linux, "⌃⇧F13" on macOS.
pub fn display_binding(binding: &HotkeyBinding, platform: HotkeyPlatform) -> String {
    // No usable key → no label
    if !is_valid_binding(binding) {
        return String::new();
    }
    let key = accelerator_key(&binding.key).unwrap_or_else(|| binding.key.clone());
    let m = binding.modifiers;
    // Windows/Linux keyboards say "PrtSc"; macOS keeps the full name
    let label = if key == "PrintScreen" && platform != HotkeyPlatform::Macos {
        "PrtSc".to_owned()
    } else {
        key
    };
    // macOS: symbols in the system order ⌃⌥⇧⌘, no separators
    if platform == HotkeyPlatform::Macos {
        let mut out = String::new();
        // One symbol per active modifier
        for (on, symbol) in [(m.ctrl, "⌃"), (m.alt, "⌥"), (m.shift, "⇧"), (m.meta, "⌘")] {
            // Only the modifiers that are held
            if on {
                out.push_str(symbol);
            }
        }
        out.push_str(&label);
        // The symbols then the key label
        return out;
    }
    // Windows/Linux: words joined with " + " (the Windows key is "Win", elsewhere "Super")
    let meta = if platform == HotkeyPlatform::Windows {
        "Win"
    } else {
        "Super"
    };
    let mut parts: Vec<&str> = Vec::new();
    // Words in the fixed order Ctrl, Shift, Alt, meta
    for (on, word) in [
        (m.ctrl, "Ctrl"),
        (m.shift, "Shift"),
        (m.alt, "Alt"),
        (m.meta, meta),
    ] {
        // Only the modifiers that are held
        if on {
            parts.push(word);
        }
    }
    parts.push(&label);
    parts.join(" + ")
}

/// The `global-hotkey` (W3C `Code`) name of an `InputKey` main key: "KeyA", "Digit1", "Numpad7", "PrintScreen".
pub fn global_hotkey_code(key: &str) -> Option<String> {
    // Canonical name first, so aliases (Snapshot, Oem3...) share one answer
    let canonical = canonical_key(key);
    let mut chars = canonical.chars();
    // Letters A-Z → KeyA..KeyZ
    if let (Some(c), None) = (chars.next(), chars.next())
        && c.is_ascii_uppercase()
    {
        // The code name is Key + the letter
        return Some(format!("Key{c}"));
    }
    // D0..D9 → Digit0..Digit9
    if let Some(d) = digit_suffix(canonical, "D") {
        return Some(format!("Digit{d}"));
    }
    // NumPad0..9 → Numpad0..9
    if let Some(d) = digit_suffix(canonical, "NumPad") {
        return Some(format!("Numpad{d}"));
    }
    // F1..F24 keep their name
    if function_key_number(canonical).is_some() {
        return Some(canonical.to_owned());
    }
    // Named keys: the first W3C code whose InputKey name has the same virtual-key code (Enter before NumpadEnter)
    let code = key_code_of(canonical)?;
    SPECIAL_CODES
        .iter()
        .find(|(_, name)| key_code_of(name) == Some(code))
        .map(|(w3c, _)| (*w3c).to_owned())
}
