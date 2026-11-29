//! Drawing of the actions toolbar strip (S-SHELL-09). Every branch is one `render_*` call (convention §8).

use super::strip_model::{EntryView, StripAction, StripView};
use super::widgets::{Look, render_icon_button, render_rule, render_text};
use egui::{Label, RichText, Sense, Ui};
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::widgets::context_menu;

/// Everything the strip is drawn with.
pub struct Draw<'a> {
    /// Theme and translations.
    pub look: Look<'a>,
    /// What to show.
    pub view: &'a StripView,
}

/// The draggable "ShareX" handle with the right-click menu.
fn render_handle(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<StripAction>) {
    let view = draw.view;
    let text = RichText::new("ShareX")
        .strong()
        .color(draw.look.theme.palette().text);
    let response = ui.add(Label::new(text).sense(Sense::click_and_drag()));
    a11y::annotate(ui.ctx(), &response, "s-at-handle");
    a11y::set_label(ui.ctx(), &response, &view.handle_title);
    let response = response.on_hover_text(&view.handle_title);
    // A drag of an unlocked strip moves the window
    if response.drag_started() && view.movable {
        out.push(StripAction::Drag);
    }
    let entries = view.menu();
    let picked = context_menu(&response, draw.look.theme, "s-at-menu", &entries);
    // A picked menu entry becomes its action
    out.extend(picked.and_then(|index| view.menu_action(index)));
}

/// A button of a job.
fn render_job(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<StripAction>, entry: &EntryView, icon: Icon) {
    render_icon_button(
        ui,
        &draw.look,
        out,
        (&entry.id, icon, &entry.title),
        StripAction::Run(entry.job.clone()),
        true,
    );
}

/// One entry: a button, or the rule of a separator.
fn render_entry(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<StripAction>, entry: &EntryView) {
    // A separator has no glyph
    match entry.icon {
        Some(icon) => render_job(ui, draw, out, entry, icon),
        None => render_rule(ui, &draw.look, &entry.id),
    }
}

/// The hint shown while something is dragged over.
fn render_hint(ui: &mut Ui, draw: &Draw<'_>, text: &str) {
    render_text(ui, &draw.look, "s-at-drop", text);
}

/// The whole strip; returns what the user asked for.
pub fn show_strip(ui: &mut Ui, draw: &Draw<'_>) -> Vec<StripAction> {
    let mut out = Vec::new();
    ui.horizontal(|ui| {
        render_handle(ui, draw, &mut out);
        render_rule(ui, &draw.look, "s-at-handle-rule");
        // Every entry in list order
        for entry in &draw.view.entries {
            render_entry(ui, draw, &mut out, entry);
        }
        // The hint shows only while dragging
        if let Some(text) = &draw.view.drop_hint {
            render_hint(ui, draw, text);
        }
    });
    out
}
