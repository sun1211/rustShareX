//! Menus built from command metadata (architect §7.1, §9.15, plan R5-06): label, shortcut and enabled state all come
//! from the registry, so a command added by a feature shows up everywhere without UI code.
//!
//! Original: `ToolStripMenuItem` lists built by hand in `MainForm`. Ported from: `$TS` command palette and menu
//! builders. Nothing here draws (see `menus_view`).

use eframe::egui::{Context, Event, Key, KeyboardShortcut, Modifiers};
use sx_contracts::origin::Origin;
use sx_kernel::dispatcher::Request;
use sx_kernel::i18n::I18n;
use sx_kernel::{CommandError, ReadView, Registry};

/// One command as a menu shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuRow {
    /// The command id.
    pub id: &'static str,
    /// The translated label.
    pub label: String,
    /// The id's first part (`capture` in `capture.region`); menus group by it.
    pub group: String,
    /// The default shortcut as text (`Ctrl+Z`).
    pub shortcut: Option<String>,
    /// Whether the command's precondition holds now.
    pub enabled: bool,
    /// The translated reason it is disabled.
    pub reason: Option<String>,
}

/// Builds the rows of every command whose id or label key contains `filter`, in id order.
pub fn build_menu(registry: &Registry, view: &ReadView, i18n: &I18n, filter: Option<&str>) -> Vec<MenuRow> {
    registry
        .commands(filter)
        .into_iter()
        .map(|info| {
            // Only a refused precondition disables the row; a command that needs params stays pickable
            let refusal = match registry.enabled(info.id, view, &serde_json::Value::Null) {
                Err(CommandError::Disabled(message)) => Some(i18n.message(&message)),
                _ => None,
            };
            MenuRow {
                id: info.id,
                label: i18n.tr(info.meta.label_key),
                group: info.id.split('.').next().unwrap_or_default().to_owned(),
                shortcut: info.meta.default_shortcut.map(str::to_owned),
                enabled: refusal.is_none(),
                reason: refusal,
            }
        })
        .collect()
}

/// The command ids of `rows`, in order.
pub fn get_menu_ids(rows: &[MenuRow]) -> Vec<&'static str> {
    rows.iter().map(|r| r.id).collect()
}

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
