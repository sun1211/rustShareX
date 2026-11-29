//! Drawing of the QR window (S-TOOL-11). Every branch is one `render_*` call; what to show is decided in `model`
//! (convention §8).

use super::model::{QrAction, QrView};
use crate::data_tools::ui::kit::{AreaLook, Look, render_area, render_button, render_muted, render_number};
use egui::{TextureHandle, Ui, Vec2};
use sx_ui_kit::a11y;

/// Everything the window is drawn with.
pub struct Draw<'a> {
    /// Theme and translations.
    pub look: Look<'a>,
    /// What to show.
    pub view: &'a QrView,
    /// The uploaded code picture.
    pub texture: Option<&'a TextureHandle>,
}

/// The three scan buttons of the toolbar.
fn render_toolbar(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<QrAction>) {
    // The steps below run in order in `render_toolbar`
    ui.horizontal(|ui| {
        let screen = ("s-qr-scan-screen", "qr-scan-screen");
        render_button(ui, draw.look, out, screen, QrAction::ScanScreen, true);
        let region = ("s-qr-scan-region", "qr-scan-region");
        render_button(ui, draw.look, out, region, QrAction::ScanRegion, true);
        let image = ("s-qr-scan-image", "qr-scan-image");
        render_button(ui, draw.look, out, image, QrAction::ScanImage, true);
    });
}

/// The content box, the size field and the status line.
fn render_inputs(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<QrAction>) {
    // The steps below run in order in `render_inputs`
    let hint = draw.look.i18n.tr("qr-placeholder");
    let area = AreaLook {
        id: "s-qr-content",
        label: "qr-content",
        hint: &hint,
        rows: 6,
        read_only: false,
        mono: false,
    };
    render_area(ui, draw.look, out, &area, &draw.view.text, QrAction::Text);
    let size = ("s-qr-size", "qr-size");
    render_number(
        ui,
        draw.look,
        out,
        size,
        (0.0, 2048.0, 64.0),
        draw.view.size,
        QrAction::Size,
    );
    render_muted(ui, draw.look, "s-qr-status", &draw.view.status);
}

/// The code on a white square (a code needs a light quiet zone in both themes).
fn render_code(ui: &mut Ui, draw: &Draw<'_>, texture: &TextureHandle) {
    let image = ui.add(egui::Image::new(texture).fit_to_exact_size(Vec2::splat(256.0)));
    a11y::annotate(ui.ctx(), &image, "s-qr-preview");
    a11y::set_label(ui.ctx(), &image, &draw.look.i18n.tr("qr-preview-alt"));
}

/// The placeholder that says what to do without a code.
fn render_placeholder(ui: &mut Ui, draw: &Draw<'_>) {
    render_muted(ui, draw.look, "s-qr-empty", &draw.look.i18n.tr("qr-empty"));
}

/// The code, or the placeholder.
fn render_preview(ui: &mut Ui, draw: &Draw<'_>) {
    // A code with its texture is shown; anything else shows the placeholder
    match (draw.view.has_code, draw.texture) {
        (true, Some(texture)) => render_code(ui, draw, texture),
        _ => render_placeholder(ui, draw),
    }
}

/// Copy, Save and Upload of the code.
fn render_code_actions(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<QrAction>) {
    // The steps below run in order in `render_code_actions`
    let on = draw.view.has_code;
    ui.horizontal(|ui| {
        render_button(ui, draw.look, out, ("s-qr-copy", "qr-copy"), QrAction::Copy, on);
        render_button(ui, draw.look, out, ("s-qr-save", "qr-save"), QrAction::Save, on);
        render_button(
            ui,
            draw.look,
            out,
            ("s-qr-upload", "qr-upload"),
            QrAction::Upload,
            on,
        );
    });
}

/// Draws the whole window and returns what the user asked for.
pub fn show_qr(ui: &mut Ui, draw: &Draw<'_>) -> Vec<QrAction> {
    // The steps below run in order in `show_qr`
    let mut out = Vec::new();
    render_toolbar(ui, draw, &mut out);
    ui.separator();
    render_inputs(ui, draw, &mut out);
    render_preview(ui, draw);
    render_code_actions(ui, draw, &mut out);
    out
}
