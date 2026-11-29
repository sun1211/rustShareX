//! Drawing of the toolbar editor (S-SHELL-10). Every branch is one `render_*` call (convention §8).

use super::editor_model::{ChoiceView, EditorAction, EditorView};
use super::widgets::{Look, render_button, render_icon_button};
use egui::{Key, Ui};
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

/// The Add menu; a pick reports the job.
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
    let picked = menu_list(ui, draw.look.theme, "s-te-menu", &entries);
    // A pick adds that job
    out.extend(
        picked
            .and_then(|i| choices.get(i))
            .map(|c| EditorAction::Add(c.job.clone())),
    );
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
    if let Some(choices) = &draw.view.add_menu {
        render_add_menu(ui, draw, &mut out, choices);
    }
    render_list(ui, draw, &mut out);
    // Delete removes the selected row
    out.extend(
        ui.input(|i| i.key_pressed(Key::Delete))
            .then_some(EditorAction::Delete),
    );
    out
}
