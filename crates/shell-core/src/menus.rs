//! The rows of a menu, built from command metadata (architect §7.1, §9.15, plan R5-06): label, shortcut and enabled state all come
//! from the registry, so a command added by a feature shows up everywhere without UI code.
//!
//! Original: `ToolStripMenuItem` lists built by hand in `MainForm`. Ported from: `$TS` command palette and menu builders.
//! Nothing here reads keys or draws: the shortcut text is parsed in `crates/shell`, which knows the key names of the UI toolkit.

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
