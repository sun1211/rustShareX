//! Drawing of the inspect window tool (S-TOOL-23). Every branch is one `render_*` call (convention §8); what to show
//! was decided in `inspect_model`.
//!
//! Original: `InspectWindowWindow`. Ported from `$TS window-tools-windows.tsx`.

use super::inspect_model::{InspectAction, InspectView};
use super::widgets::{
    Choice, Look, render_button, render_error, render_primary, render_select, render_switch_enabled,
    render_text,
};
use egui::{Sense, Ui};
use sx_ui_kit::a11y;
use sx_ui_kit::widgets::{SliderSpec, slider};

/// Everything the window is drawn with.
pub struct Draw<'a> {
    /// Theme and translations.
    pub look: Look<'a>,
    /// What to show.
    pub view: &'a InspectView,
}

/// The pick buttons; the pick needs a wired picker and waits for one answer at a time.
fn render_pickers(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<InspectAction>) {
    let enabled = draw.view.can_pick && !draw.view.picking;
    render_primary(
        ui,
        &draw.look,
        out,
        ("iw-pick-window", "iw-pick-window"),
        InspectAction::Pick(false),
        enabled,
    );
    render_button(
        ui,
        &draw.look,
        out,
        ("iw-pick-control", "iw-pick-control"),
        InspectAction::Pick(true),
        enabled,
    );
}

/// The line shown while a pick waits.
fn render_waiting(ui: &mut Ui, draw: &Draw<'_>) {
    // Only a waiting pick shows it
    if draw.view.picking {
        render_text(ui, &draw.look, "iw-picking", &draw.look.i18n.tr("iw-picking"));
    }
}

/// The window list.
fn render_list(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<InspectAction>) {
    let mut options = draw.view.entries.clone();
    // The first entry is the placeholder, which has no text of its own
    options[0] = draw.look.i18n.tr("iw-select");
    let label = draw.look.i18n.tr("iw-list-label");
    let choice = Choice {
        id: "iw-list",
        label: &label,
        options: &options,
        selected: Some(draw.view.selected),
        placeholder: &options[0],
        enabled: true,
        width: 360.0,
    };
    render_select(ui, &draw.look, out, &choice, InspectAction::Select);
}

/// The title shown above the rows.
fn title_text(draw: &Draw<'_>) -> String {
    // No target, an untitled one, or its title
    match draw.view.title.as_deref() {
        None => draw.look.i18n.tr("iw-no-target"),
        Some("") => draw.look.i18n.tr("iw-untitled"),
        Some(title) => title.to_owned(),
    }
}

/// The line under the title: the process, or the hint to pick.
fn subtitle_text(draw: &Draw<'_>) -> String {
    draw.view
        .process
        .clone()
        .unwrap_or_else(|| draw.look.i18n.tr("iw-pick-hint"))
}

/// The Window / Control badge.
fn render_kind(ui: &mut Ui, draw: &Draw<'_>) {
    // A child control is labelled "Control", a top-level window "Window"
    let key = if draw.view.is_control {
        "iw-control"
    } else {
        "iw-window"
    };
    render_text(ui, &draw.look, "iw-type", &draw.look.i18n.tr(key));
}

/// The header: title, subtitle and badge.
fn render_header(ui: &mut Ui, draw: &Draw<'_>) {
    render_text(ui, &draw.look, "iw-title", &title_text(draw));
    render_text(ui, &draw.look, "iw-subtitle", &subtitle_text(draw));
    render_kind(ui, draw);
}

/// The Always on top switch and the opacity slider of a top-level window.
fn render_settings(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<InspectAction>) {
    render_text(ui, &draw.look, "iw-settings", &draw.look.i18n.tr("iw-settings"));
    render_switch_enabled(
        ui,
        &draw.look,
        out,
        ("iw-topmost", "iw-topmost"),
        draw.view.top_most,
        draw.view.top_most_supported,
        InspectAction::TopMost,
    );
    render_topmost_note(ui, draw);
    let label = draw.look.i18n.tr("iw-opacity");
    let spec = SliderSpec {
        id: "iw-opacity",
        label: &label,
        min: 10.0,
        max: 100.0,
        step: 1.0,
        suffix: "%",
        show_value: true,
        enabled: draw.view.opacity_supported,
        width: 320.0,
    };
    let mut value = draw.view.opacity;
    // A move of the slider reports the new percent
    if slider(ui, draw.look.theme, &spec, &mut value).changed() {
        out.push(InspectAction::Opacity(value));
    }
    render_opacity_note(ui, draw);
}

/// Why Always on top can never work here (macOS); nothing where it can.
fn render_topmost_note(ui: &mut Ui, draw: &Draw<'_>) {
    // A platform that can do it needs no note
    if draw.view.top_most_supported {
        return;
    }
    render_text(
        ui,
        &draw.look,
        "iw-topmost-impossible",
        &draw.look.i18n.tr("iw-topmost-impossible"),
    );
}

/// Why the opacity slider is disabled here; nothing where it works.
fn render_opacity_note(ui: &mut Ui, draw: &Draw<'_>) {
    // A platform that can do it needs no note
    if draw.view.opacity_supported {
        return;
    }
    render_text(
        ui,
        &draw.look,
        "iw-opacity-unsupported",
        &draw.look.i18n.tr("iw-opacity-unsupported"),
    );
}

/// The settings card; controls have no window settings.
fn render_settings_card(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<InspectAction>) {
    // Only a top-level window can be put on top or faded
    if !draw.view.is_control {
        render_settings(ui, draw, out);
    }
}

/// One property row.
fn render_row(ui: &mut Ui, draw: &Draw<'_>, row: &(String, String)) {
    let id = format!("iw-row-{}", row.0.to_lowercase().replace(' ', "-"));
    render_text(ui, &draw.look, &id, &format!("{}: {}", row.0, row.1));
}

/// The rows of the target.
fn render_rows(ui: &mut Ui, draw: &Draw<'_>) {
    // One line per property
    for row in &draw.view.rows {
        render_row(ui, draw, row);
    }
}

/// The body: the rows and settings of a target, or the empty note.
fn render_body(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<InspectAction>) {
    // Without a target only the empty note shows
    if draw.view.title.is_none() {
        return render_text(ui, &draw.look, "iw-empty", &draw.look.i18n.tr("iw-empty"));
    }
    render_settings_card(ui, draw, out);
    render_rows(ui, draw);
}

/// The failure line of the last change.
fn render_failure(ui: &mut Ui, draw: &Draw<'_>) {
    // Only a refused change shows it
    if let Some(reason) = &draw.view.error {
        render_error(ui, &draw.look, "iw-error", reason);
    }
}

/// Draws the window and returns what the user did.
pub fn show_inspect(ui: &mut Ui, draw: &Draw<'_>) -> Vec<InspectAction> {
    let mut out = Vec::new();
    // The window shows its own state through one root node
    let rect = ui.max_rect();
    let root = ui.interact(rect, ui.scope_id().with("s-tool-23"), Sense::hover());
    a11y::annotate(ui.ctx(), &root, "s-tool-23");
    // Top to bottom: how to choose a target, the target's header and the last failure
    render_pickers(ui, draw, &mut out);
    render_waiting(ui, draw);
    render_list(ui, draw, &mut out);
    render_header(ui, draw);
    render_failure(ui, draw);
    render_body(ui, draw, &mut out);
    // Copy needs at least one property row to put on the clipboard
    let has_rows = !draw.view.rows.is_empty();
    render_button(
        ui,
        &draw.look,
        &mut out,
        ("iw-copy", "iw-copy"),
        InspectAction::Copy,
        has_rows,
    );
    render_button(
        ui,
        &draw.look,
        &mut out,
        ("iw-refresh", "iw-refresh"),
        InspectAction::Refresh,
        true,
    );
    out
}
