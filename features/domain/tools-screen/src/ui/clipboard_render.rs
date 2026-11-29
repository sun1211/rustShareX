//! Drawing of the clipboard viewer (S-TOOL-26). Every branch is one `render_*` call (convention §8); what to show
//! was decided in `clipboard_model`.
//!
//! Original: `ClipboardViewerWindow`. Ported from `$TS clipboard-monitor-windows.tsx`.

use super::clipboard_model::{Body, ClipboardAction, ClipboardView};
use super::widgets::{Field, Look, render_area, render_button, render_error, render_primary, render_text};
use egui::{Sense, TextureHandle, Ui, Vec2};
use sx_contracts::message::MessageArg;
use sx_ui_kit::a11y;
use sx_ui_kit::widgets::{ListItem, TextKind, list_box};

/// Everything the window is drawn with.
pub struct Draw<'a> {
    /// Theme and translations.
    pub look: Look<'a>,
    /// What to show.
    pub view: &'a ClipboardView,
    /// The preview picture, when the body is one.
    pub texture: Option<&'a TextureHandle>,
}

/// "2 formats".
fn count_text(draw: &Draw<'_>) -> String {
    let count = MessageArg::Int(draw.view.formats.len() as i64);
    draw.look.i18n.tr_args("cv-count", &[("n", count)], None)
}

/// The format list.
fn render_formats(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ClipboardAction>) {
    let ids: Vec<String> = draw
        .view
        .formats
        .iter()
        .map(|f| format!("cv-format-{}", f.0))
        .collect();
    let items: Vec<ListItem<'_>> = draw
        .view
        .formats
        .iter()
        .zip(&ids)
        .map(|(f, id)| ListItem { id, label: f.1 })
        .collect();
    let label = draw.look.i18n.tr("cv-formats");
    let picked = list_box(
        ui,
        draw.look.theme,
        "cv-formats",
        &label,
        &items,
        draw.view.selected,
    );
    // A click on another format chooses it
    if let Some(index) = picked.filter(|i| Some(*i) != draw.view.selected) {
        out.push(ClipboardAction::Choose(index));
    }
}

/// The note under an empty list.
fn render_none(ui: &mut Ui, draw: &Draw<'_>) {
    // Only an empty clipboard shows it
    if draw.view.formats.is_empty() {
        render_text(ui, &draw.look, "cv-none", &draw.look.i18n.tr("cv-none"));
    }
}

/// The detail line under the title.
fn detail_text(draw: &Draw<'_>) -> String {
    // Nothing chosen, nothing to preview, or the format's own detail
    match (&draw.view.detail, draw.view.unavailable) {
        (None, _) => draw.look.i18n.tr("cv-select"),
        (Some(_), true) => draw.look.i18n.tr("cv-unavailable"),
        (Some(detail), false) => detail.clone(),
    }
}

/// The title and the detail.
fn render_header(ui: &mut Ui, draw: &Draw<'_>) {
    let title = draw
        .view
        .title
        .map_or_else(|| draw.look.i18n.tr("cv-heading"), str::to_owned);
    render_text(ui, &draw.look, "cv-title", &title);
    render_text(ui, &draw.look, "cv-detail", &detail_text(draw));
}

/// The text preview.
fn render_text_body(ui: &mut Ui, draw: &Draw<'_>, text: &str) {
    let mut shown = text.to_owned();
    let label = draw.look.i18n.tr("cv-heading");
    let field = Field {
        id: "cv-text",
        label: &label,
        hint: "",
        kind: TextKind::Single,
        enabled: true,
        width: 480.0,
    };
    render_area(ui, &draw.look, &field, 14, true, &mut shown);
}

/// The picture preview, scaled to fit.
fn render_image_body(ui: &mut Ui, draw: &Draw<'_>) {
    // A picture that could not be decoded shows nothing
    let Some(texture) = draw.texture else {
        return;
    };
    let room = ui.available_size().max(Vec2::splat(64.0));
    let image = ui.add(egui::Image::new(texture).max_size(room).sense(Sense::hover()));
    a11y::annotate(ui.ctx(), &image, "cv-image");
}

/// A message in place of the preview.
fn render_message(ui: &mut Ui, draw: &Draw<'_>, text: &str) {
    render_text(ui, &draw.look, "cv-message", text);
}

/// A failure in place of the preview.
fn render_failure(ui: &mut Ui, draw: &Draw<'_>, reason: &str) {
    render_error(ui, &draw.look, "cv-message", reason);
}

/// The preview of the chosen format.
fn render_body(ui: &mut Ui, draw: &Draw<'_>) {
    // Each kind of body has its own drawing
    match &draw.view.body {
        Body::Text(text) => render_text_body(ui, draw, text),
        Body::Image { .. } => render_image_body(ui, draw),
        Body::Empty => render_message(ui, draw, &draw.look.i18n.tr("cv-empty")),
        Body::Failure(reason) => render_failure(ui, draw, reason),
    }
}

/// Draws the window and returns what the user did.
pub fn show_clipboard(ui: &mut Ui, draw: &Draw<'_>) -> Vec<ClipboardAction> {
    let mut out = Vec::new();
    // The window shows its own state through one root node
    let rect = ui.max_rect();
    let root = ui.interact(rect, ui.scope_id().with("s-tool-26"), Sense::hover());
    a11y::annotate(ui.ctx(), &root, "s-tool-26");
    render_text(ui, &draw.look, "cv-count", &count_text(draw));
    render_formats(ui, draw, &mut out);
    render_none(ui, draw);
    render_header(ui, draw);
    render_button(
        ui,
        &draw.look,
        &mut out,
        ("cv-refresh", "cv-refresh"),
        ClipboardAction::Refresh,
        true,
    );
    render_primary(
        ui,
        &draw.look,
        &mut out,
        ("cv-clear", "cv-clear"),
        ClipboardAction::Clear,
        true,
    );
    render_body(ui, draw);
    out
}
