//! Keyboard events → the editor's key names (Avalonia `Key` members, as `EditorCore::key_down` and the toolbar hotkeys use them).
//!
//! Ported from `$TS packages/ui-dom/src/editor/canvas/keys.ts`.

use sx_editor_core::KeyModifiers;

/// A key press as the editor receives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyEvent<'a> {
    /// The physical key code (`KeyV`, `Digit5`, `ArrowLeft`).
    pub code: &'a str,
    /// Control held.
    pub ctrl: bool,
    /// Shift held.
    pub shift: bool,
    /// Alt held.
    pub alt: bool,
    /// Command (macOS) or Windows key held.
    pub meta: bool,
}

/// The key name of a press, or `None` for keys the editor never handles (modifiers alone, media keys).
#[must_use]
pub fn editor_key_name(code: &str, mac: bool) -> Option<String> {
    // Keys without a name in the table
    let name = sx_hotkeys_model::input_key_from_code(code)?;
    // macOS: the delete key deletes the selection (Mac laptops have no forward Delete key)
    if mac && name == "Back" {
        return Some("Delete".to_owned());
    }
    // The WinForms table (global hotkeys) and Avalonia differ in case for three names
    let avalonia = match name.as_str() {
        "Oemplus" => "OemPlus",
        "Oemcomma" => "OemComma",
        "Oemtilde" => "OemTilde",
        other => other,
    };
    Some(avalonia.to_owned())
}

/// How macOS writes the keys of a shortcut hint.
const MAC_KEYS: [(&str, &str); 7] = [
    ("Delete", "⌫"),
    ("Home", "↖"),
    ("End", "↘"),
    ("PageUp", "⇞"),
    ("PageDown", "⇟"),
    ("Enter", "↩"),
    ("Esc", "⎋"),
];

/// A shortcut hint as each OS writes it: `Ctrl+Shift+C` stays on Windows and Linux and becomes `⇧⌘C` on macOS (system order ⌃⌥⇧⌘).
#[must_use]
pub fn platform_shortcut(hint: &str, mac: bool) -> String {
    // Windows and Linux keep the original text
    if !mac {
        return hint.to_owned();
    }
    let parts: Vec<&str> = hint.split('+').collect();
    let key = parts.last().copied().unwrap_or("");
    let modifiers = &parts[..parts.len().saturating_sub(1)];
    let has = |name: &str| modifiers.contains(&name);
    // Modifiers in Apple's order; Ctrl is ⌘ because the editor reads ⌘ as Ctrl
    let mut text = String::new();
    // Each modifier word becomes its symbol, in the system order
    for (name, symbol) in [("Control", "⌃"), ("Alt", "⌥"), ("Shift", "⇧"), ("Ctrl", "⌘")] {
        // Held modifiers only
        if has(name) {
            text.push_str(symbol);
        }
    }
    // The key itself: a system symbol or the text as written
    let symbol = MAC_KEYS
        .iter()
        .find(|(name, _)| *name == key)
        .map_or(key, |(_, s)| *s);
    text.push_str(symbol);
    text
}

/// Modifiers as the editor sees them: ⌘ counts as Ctrl on macOS, so one shortcut table serves every platform.
#[must_use]
pub const fn editor_modifiers(event: &KeyEvent<'_>, mac: bool) -> KeyModifiers {
    KeyModifiers {
        // Command plays Ctrl on macOS
        ctrl: if mac { event.meta || event.ctrl } else { event.ctrl },
        shift: event.shift,
        alt: event.alt,
        // The original has no Windows-key shortcuts
        meta: false,
    }
}
