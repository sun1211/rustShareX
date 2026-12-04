//! Drawing of the toolbar editor (S-SHELL-10). Every branch is one `render_*` call (convention §8).

use super::editor_model::{ChoiceView, EditorAction, EditorView};
use super::widgets::{Look, render_button, render_icon_button};
use egui::{Id, Key, ScrollArea, Ui};
use sx_ui_kit::icons::Icon;
use sx_ui_kit::widgets::{ListItem, MenuEntry, MenuItem, MenuKind, list_box, menu_list};

/// Everything the editor is drawn with.
pub struct Draw<'a> {
    /// Theme and translations.
    pub look: Look<'a>,
    /// What to show.
    pub view: &'a EditorView,
}

/// Add, Remove, Move up and Move down.
fn render_buttons(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<EditorAction>) {
    // The editor buttons
    let v = draw.view;
    ui.horizontal(|ui| {
        render_button(
            ui,
            &draw.look,
            out,
            "s-te-add",
            &v.texts[0],
            EditorAction::ToggleAdd,
            false,
            true,
        );
        render_button(
            ui,
            &draw.look,
            out,
            "s-te-remove",
            &v.texts[1],
            EditorAction::Remove,
            false,
            v.remove_enabled,
        );
        render_icon_button(
            ui,
            &draw.look,
            out,
            ("s-te-up", Icon::ArrowUp, &v.texts[2]),
            EditorAction::Up,
            v.up_enabled,
        );
        render_icon_button(
            ui,
            &draw.look,
            out,
            ("s-te-down", Icon::ArrowDown, &v.texts[3]),
            EditorAction::Down,
            v.down_enabled,
        );
    });
}

/// The edge kept free below the open Add menu, in points (the main window's menus keep the same).
const MENU_EDGE: f32 = 8.0;

/// Where the context remembers how many times the Add menu was closed.
fn menu_opening_key() -> Id {
    Id::unique("s-te-add-menu-opening")
}

/// The Add menu; a pick reports the job.
///
/// The menu lists every job, far more rows than the window holds: it gets the room that is left below the buttons and
/// scrolls inside it instead of running past the window (the cap the main window's menus get).
fn render_add_menu(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<EditorAction>, choices: &[ChoiceView]) {
    let entries: Vec<MenuEntry<'_>> = choices
        .iter()
        .map(|c| {
            MenuEntry::Item(MenuItem {
                id: &c.id,
                label: &c.label,
                icon: None,
                shortcut: None,
                kind: MenuKind::Normal,
                enabled: true,
            })
        })
        .collect();
    // Each opening has its own scroll state, so a menu that was scrolled starts at its top when it opens again
    let opening = ui
        .ctx()
        .data(|d| d.get_temp::<u64>(menu_opening_key()))
        .unwrap_or(0);
    let picked = ScrollArea::vertical()
        .id_salt(("s-te-add-menu-scroll", opening))
        .max_height((ui.available_height() - MENU_EDGE).max(0.0))
        .auto_shrink([false, true])
        .show(ui, |ui| menu_list(ui, draw.look.theme, "s-te-menu", &entries))
        .inner;
    // A pick adds that job
    out.extend(
        picked
            .and_then(|i| choices.get(i))
            .map(|c| EditorAction::Add(c.job.clone())),
    );
}

/// The Add menu while it is closed: counts the closing, so the next opening scrolls from the top.
fn render_add_menu_closed(ui: &Ui) {
    ui.ctx()
        .data_mut(|d| *d.get_temp_mut_or_insert_with::<u64>(menu_opening_key(), || 0) += 1);
}

/// The list of jobs.
fn render_list(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<EditorAction>) {
    let v = draw.view;
    let items: Vec<ListItem<'_>> = v
        .rows
        .iter()
        .map(|r| ListItem {
            id: &r.id,
            label: &r.label,
        })
        .collect();
    let picked = list_box(ui, draw.look.theme, "s-te-list", &v.texts[4], &items, v.selected);
    // A click selects the row
    out.extend(picked.map(EditorAction::Select));
}

/// The whole editor; returns what the user asked for.
pub fn show_editor(ui: &mut Ui, draw: &Draw<'_>) -> Vec<EditorAction> {
    let mut out = Vec::new();
    render_buttons(ui, draw, &mut out);
    // The Add menu shows only while open
    match &draw.view.add_menu {
        Some(choices) => render_add_menu(ui, draw, &mut out, choices),
        None => render_add_menu_closed(ui),
    }
    render_list(ui, draw, &mut out);
    // Delete removes the selected row
    out.extend(
        ui.input(|i| i.key_pressed(Key::Delete))
            .then_some(EditorAction::Delete),
    );
    out
}
