//! Keyboard events → the editor's key names (Avalonia `Key` members, as `EditorCore::key_down` and the toolbar hotkeys use them).
//!
//! Ported from `$TS packages/ui-dom/src/editor/canvas/keys.ts`.

// The key table itself lives in `sx_editor_core`: the task settings window records toolbar hotkeys with it too.
pub use sx_editor_core::{KeyEvent, editor_key_name, editor_modifiers};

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
