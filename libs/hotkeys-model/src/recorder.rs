//! Records a hotkey from keyboard events in the hotkey settings window.
//!
//! Original: `HotkeySelectionControl`; flow 03 §3. Ported from: `$TS packages/core/src/features/hotkeys/recorder.ts`.
use crate::binding::{HotkeyBinding, HotkeyModifiers, NO_MODIFIERS};
use crate::keys::key_code_of;

/// The parts of a keyboard event the recorder reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecorderKeyEvent {
    /// The physical key (W3C `KeyboardEvent.code` name), independent of the layout.
    pub code: String,
    /// Control is held.
    pub ctrl: bool,
    /// Shift is held.
    pub shift: bool,
    /// Alt is held.
    pub alt: bool,
    /// Win / Command is held.
    pub meta: bool,
}

/// What the window does with a key press during recording.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecorderResult {
    /// A complete hotkey: stop recording and store it.
    Binding(HotkeyBinding),
    /// Esc: clear the hotkey and stop recording.
    Clear,
    /// The Windows/Command key alone: stored as modifier only.
    ModifierOnly(HotkeyBinding),
    /// Ctrl/Shift/Alt alone or a key the original cannot bind: keep waiting.
    Ignored,
}

/// W3C physical key → `InputKey` member name, for keys whose names differ.
pub(crate) const SPECIAL_CODES: &[(&str, &str)] = &[
    ("Enter", "Return"),
    ("Backspace", "Back"),
    ("Escape", "Escape"),
    ("Space", "Space"),
    ("Tab", "Tab"),
    ("Delete", "Delete"),
    ("Insert", "Insert"),
    ("Home", "Home"),
    ("End", "End"),
    ("PageUp", "PageUp"),
    ("PageDown", "PageDown"),
    ("ArrowLeft", "Left"),
    ("ArrowRight", "Right"),
    ("ArrowUp", "Up"),
    ("ArrowDown", "Down"),
    ("PrintScreen", "PrintScreen"),
    ("ScrollLock", "Scroll"),
    ("Pause", "Pause"),
    ("CapsLock", "CapsLock"),
    ("NumLock", "NumLock"),
    ("ContextMenu", "Apps"),
    ("Minus", "OemMinus"),
    ("Equal", "Oemplus"),
    ("BracketLeft", "OemOpenBrackets"),
    ("BracketRight", "OemCloseBrackets"),
    ("Backslash", "OemPipe"),
    ("Semicolon", "OemSemicolon"),
    ("Quote", "OemQuotes"),
    ("Comma", "Oemcomma"),
    ("Period", "OemPeriod"),
    ("Slash", "OemQuestion"),
    ("Backquote", "Oemtilde"),
    ("NumpadMultiply", "Multiply"),
    ("NumpadAdd", "Add"),
    ("NumpadSubtract", "Subtract"),
    ("NumpadDecimal", "Decimal"),
    ("NumpadDivide", "Divide"),
    ("NumpadEnter", "Return"),
];

/// Physical keys that are modifiers on their own; they never become the main key.
const MODIFIER_CODES: &[&str] = &[
    "ControlLeft",
    "ControlRight",
    "ShiftLeft",
    "ShiftRight",
    "AltLeft",
    "AltRight",
    "MetaLeft",
    "MetaRight",
    "OSLeft",
    "OSRight",
];

/// The digits after `prefix` when `code` is `prefix` plus exactly one ASCII digit.
fn single_digit_after(code: &str, prefix: &str) -> Option<char> {
    let rest = code.strip_prefix(prefix)?;
    let mut chars = rest.chars();
    // Exactly one character, and it is a digit
    match (chars.next(), chars.next()) {
        (Some(d), None) if d.is_ascii_digit() => Some(d),
        _ => None,
    }
}

/// Function-key number of `F1`..`F24`; no zero padding.
pub(crate) fn function_key_number(name: &str) -> Option<u8> {
    let digits = name.strip_prefix('F')?;
    // Plain digits only: "F01" and "F+1" are not function keys
    if digits.is_empty() || digits.starts_with('0') || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let number: u8 = digits.parse().ok()?;
    (1..=24).contains(&number).then_some(number)
}

/// `InputKey` member name of a W3C key code (`KeyA` → `A`, `Digit1` → `D1`, `Numpad3` → `NumPad3`); `None` for keys
/// the original cannot bind.
pub fn input_key_from_code(code: &str) -> Option<String> {
    // Names that differ from the W3C ones are looked up
    if let Some((_, name)) = SPECIAL_CODES.iter().find(|(c, _)| *c == code) {
        return Some((*name).to_owned());
    }
    // KeyA..KeyZ → A..Z
    if let Some(letter) = code.strip_prefix("Key") {
        let mut chars = letter.chars();
        // Exactly one uppercase letter after "Key"
        if let (Some(l), None) = (chars.next(), chars.next())
            && l.is_ascii_uppercase()
        {
            // That letter is the key
            return Some(l.to_string());
        }
    }
    // Digit0..Digit9 → D0..D9
    if let Some(d) = single_digit_after(code, "Digit") {
        return Some(format!("D{d}"));
    }
    // Numpad0..Numpad9 → NumPad0..NumPad9
    if let Some(d) = single_digit_after(code, "Numpad") {
        return Some(format!("NumPad{d}"));
    }
    // F1..F24
    function_key_number(code).map(|_| code.to_owned())
}

/// Turns a key press during recording into what the window should do.
pub fn record_hotkey(event: &RecorderKeyEvent) -> RecorderResult {
    let modifiers = HotkeyModifiers {
        ctrl: event.ctrl,
        shift: event.shift,
        alt: event.alt,
        meta: event.meta,
    };
    // 1. Esc clears and stops (without modifiers; Ctrl+Esc is a hotkey like any other)
    if event.code == "Escape" && modifiers == NO_MODIFIERS {
        return RecorderResult::Clear;
    }
    // 2. A modifier key on its own: only the Windows/Command key is recorded, the others wait for the main key
    if MODIFIER_CODES.contains(&event.code.as_str()) {
        let is_meta = event.code.starts_with("Meta") || event.code.starts_with("OS");
        // Only the Windows/Command key counts as a modifier-only hotkey
        return if is_meta {
            RecorderResult::ModifierOnly(HotkeyBinding::new(
                "",
                HotkeyModifiers {
                    meta: true,
                    ..NO_MODIFIERS
                },
            ))
        } else {
            RecorderResult::Ignored
        };
    }
    // 3. The main key must exist in the original's key table; unknown keys cannot be bound
    match input_key_from_code(&event.code) {
        Some(key) if key_code_of(&key).is_some() => RecorderResult::Binding(HotkeyBinding { key, modifiers }),
        _ => RecorderResult::Ignored,
    }
}
