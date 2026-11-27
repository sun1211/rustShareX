//! Draws a menu from [`MenuRow`]s with the ui-kit menu list (plan R5-06). Decision-free (convention §8): it maps
//! rows to entries and reports the picked command id.

use crate::menus::MenuRow;
use eframe::egui::Ui;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{MenuEntry, MenuItem, MenuKind, menu_list};

/// The stable id of the row of command `id` (`test.ping` is `s-cmd-test-ping`).
pub fn get_row_id(id: &str) -> String {
    // Lower case, every other character a hyphen, so the id obeys the stable-id grammar
    let word = id
        .to_ascii_lowercase()
        .replace(|c: char| !c.is_ascii_alphanumeric(), "-");
    format!("s-cmd-{word}")
}

/// Draws the rows as one menu and returns the command id the user picked.
pub fn render_menu<'r>(ui: &mut Ui, theme: &Theme, id: &str, rows: &'r [MenuRow]) -> Option<&'r str> {
    // Ids and entries are built first so the entries can borrow them
    let ids: Vec<String> = rows.iter().map(|r| get_row_id(r.id)).collect();
    let entries: Vec<MenuEntry<'_>> = rows
        .iter()
        .zip(&ids)
        .map(|(row, row_id)| {
            MenuEntry::Item(MenuItem {
                id: row_id,
                label: &row.label,
                icon: None,
                shortcut: row.shortcut.as_deref(),
                kind: MenuKind::Normal,
                enabled: row.enabled,
            })
        })
        .collect();
    menu_list(ui, theme, id, &entries)
        .and_then(|picked| rows.get(picked))
        .map(|row| row.id)
}
