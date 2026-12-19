//! The keys of the menus (architect §7.1, §9.15, plan R5-06): the shortcut text of a command is parsed into egui's key and the
//! keys pressed in a frame become command requests. The rows themselves (label, shortcut text, enabled state, all from the
//! registry) are built in `sx-shell-core` and re-exported here.
//!
//! Original: `ToolStripMenuItem` lists built by hand in `MainForm`. Ported from: `$TS` command palette and menu
//! builders. Nothing here draws (see `menus_view`).

use eframe::egui::{Context, Event, Key, KeyboardShortcut, Modifiers};
use sx_contracts::origin::Origin;
use sx_kernel::dispatcher::Request;
pub use sx_shell_core::menus::{MenuRow, build_menu, get_menu_ids};

/// Parses `Ctrl+Shift+Z` style text. `Ctrl` and `Cmd` both mean the platform's command key. `None` for an unknown
/// key name, a missing key or a lone modifier.
pub fn parse_shortcut(text: &str) -> Option<KeyboardShortcut> {
    let mut modifiers = Modifiers::NONE;
    let mut key = None;
    // The last part is the key; every part before it is a modifier
    for part in text.split('+') {
        let part = part.trim();
        // Modifier names first; anything else is the key
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "cmd" | "command" => modifiers |= Modifiers::COMMAND,
            "shift" => modifiers |= Modifiers::SHIFT,
            "alt" | "option" => modifiers |= Modifiers::ALT,
            // Anything else must be the key, and only one key is allowed
            other => {
                // A second key makes the text invalid
                if key.is_some() {
                    // Refuse the whole shortcut
                    return None;
                }
                key = Some(parse_key(part, other)?);
            }
        }
    }
    key.map(|k| KeyboardShortcut::new(modifiers, k))
}

/// The key named `name` (lower case); `original` keeps the case egui names keys with; `plus` and `minus` stand for the symbols the separator would swallow.
fn parse_key(original: &str, name: &str) -> Option<Key> {
    // Names egui does not know as typed
    match name {
        "plus" => Some(Key::Plus),
        "minus" => Some(Key::Minus),
        "del" => Some(Key::Delete),
        "esc" => Some(Key::Escape),
        _ => Key::from_name(original),
    }
}

/// Whether a key went down this frame, so the shell builds the menu rows only when a shortcut could match.
pub fn has_key_press(ctx: &Context) -> bool {
    ctx.input(|i| {
        i.events
            .iter()
            .any(|e| matches!(e, Event::Key { pressed: true, .. }))
    })
}

/// Whether `shortcut` may fire while a text field has the focus: only chords with Ctrl/Cmd or Alt, so typing,
/// Delete and the arrows stay with the field.
pub fn is_chord(shortcut: &KeyboardShortcut) -> bool {
    shortcut.modifiers.command || shortcut.modifiers.alt
}

/// Consumes the shortcuts pressed this frame and returns a request for each enabled command that owns one.
/// `typing` is true while a text field has the focus.
pub fn shortcut_requests(ctx: &Context, rows: &[MenuRow], typing: bool) -> Vec<Request> {
    rows.iter()
        .filter(|row| row.enabled)
        .filter_map(|row| {
            let shortcut = parse_shortcut(row.shortcut.as_deref()?)?;
            // A bare key belongs to the text field while one is focused
            if typing && !is_chord(&shortcut) {
                return None;
            }
            // Consuming stops the same key from reaching a text field
            let pressed = ctx.input_mut(|i| i.consume_shortcut(&shortcut));
            pressed.then(|| Request::new(row.id, Origin::Shortcut))
        })
        .collect()
}
