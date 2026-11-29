//! Drawing of the borderless window tool (S-TOOL-22). Every branch is one `render_*` call (convention §8); what to
//! show was decided in `borderless_model`.
//!
//! Original: `BorderlessWindowWindow`. Ported from `$TS window-tools-windows.tsx`.

use super::borderless_model::{BorderlessAction, BorderlessView};
use super::widgets::{
    Choice, Field, Look, render_error, render_field, render_primary, render_select, render_switch,
    render_text,
};
use egui::{Sense, Ui};
use sx_ui_kit::a11y;
use sx_ui_kit::widgets::TextKind;

/// Everything the window is drawn with.
pub struct Draw<'a> {
    /// Theme and translations.
    pub look: Look<'a>,
    /// What to show.
    pub view: &'a BorderlessView,
}

/// The entries with the placeholder's text filled in.
fn entries(draw: &Draw<'_>) -> Vec<String> {
    let mut list = draw.view.entries.clone();
    // The first entry is the placeholder, which has no text of its own
    list[0] = draw.look.i18n.tr("bw-select");
    list
}

/// The window list.
fn render_list(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<BorderlessAction>) {
    let options = entries(draw);
    let label = draw.look.i18n.tr("bw-list-label");
    let choice = Choice {
        id: "bw-list",
        label: &label,
        options: &options,
        selected: Some(draw.view.selected),
        placeholder: &options[0],
        enabled: true,
        width: 360.0,
    };
    render_select(ui, &draw.look, out, &choice, BorderlessAction::Select);
}

/// The title box.
fn render_title(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<BorderlessAction>) {
    let label = draw.look.i18n.tr("bw-title-label");
    let hint = draw.look.i18n.tr("bw-title-hint");
    let field = Field {
        id: "bw-title",
        label: &label,
        hint: &hint,
        kind: TextKind::Single,
        enabled: true,
        width: 360.0,
    };
    render_field(
        ui,
        &draw.look,
        out,
        &field,
        &draw.view.title,
        BorderlessAction::Title,
    );
}

/// The failure line of the last toggle.
fn render_failure(ui: &mut Ui, draw: &Draw<'_>) {
    // Only a refused toggle shows it
    if let Some(reason) = &draw.view.error {
        render_error(ui, &draw.look, "bw-error", reason);
    }
}

/// The three option switches.
fn render_options(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<BorderlessAction>) {
    render_text(ui, &draw.look, "bw-options", &draw.look.i18n.tr("bw-options"));
    render_switch(
        ui,
        &draw.look,
        out,
        ("bw-remember", "bw-remember"),
        draw.view.remember,
        BorderlessAction::Remember,
    );
    render_switch(
        ui,
        &draw.look,
        out,
        ("bw-close", "bw-close"),
        draw.view.close_after,
        BorderlessAction::CloseAfter,
    );
    render_switch(
        ui,
        &draw.look,
        out,
        ("bw-taskbar", "bw-taskbar"),
        draw.view.taskbar,
        BorderlessAction::Taskbar,
    );
}

/// Draws the window and returns what the user did.
pub fn show_borderless(ui: &mut Ui, draw: &Draw<'_>) -> Vec<BorderlessAction> {
    let mut out = Vec::new();
    // The window shows its own state through one root node
    let rect = ui.max_rect();
    let root = ui.interact(rect, ui.scope_id().with("s-tool-22"), Sense::hover());
    a11y::annotate(ui.ctx(), &root, "s-tool-22");
    // Top to bottom: headings, the window list, the title box and the last failure
    render_text(ui, &draw.look, "bw-heading", &draw.look.i18n.tr("bw-heading"));
    render_text(ui, &draw.look, "bw-window", &draw.look.i18n.tr("bw-window"));
    render_list(ui, draw, &mut out);
    render_title(ui, draw, &mut out);
    render_failure(ui, draw);
    // Then the three options, the hint and the primary action that needs a chosen window
    render_options(ui, draw, &mut out);
    render_text(ui, &draw.look, "bw-hint", &draw.look.i18n.tr("bw-hint"));
    render_primary(
        ui,
        &draw.look,
        &mut out,
        ("bw-toggle", "bw-toggle"),
        BorderlessAction::Toggle,
        draw.view.can_toggle,
    );
    out
}
