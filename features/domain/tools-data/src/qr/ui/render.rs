//! Drawing of the QR window (S-TOOL-11). Every branch is one `render_*` call; what to show is decided in `model`
//! (convention §8).

use super::model::{QrAction, QrView};
use crate::data_tools::ui::kit::{Look, render_muted};
use egui::{Color32, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle, Ui, Vec2};
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::{H_SM, RADIUS_SM};
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, NumberFieldSpec, Pane, TextAreaSpec, ToolPart, ToolSpec, button_ex, field,
    measure_button_ex, number_field, text_area, tool_frame, tool_row,
};

/// The code column (`.tool-qr-side`) and the input column (`.tool-main`).
const SIDE: Pane = Pane {
    width: 380.0,
    pad: 16,
    gap: 12.0,
};
const MAIN: Pane = Pane {
    width: 0.0,
    pad: 16,
    gap: 8.0,
};
/// The side of the code box (`.tool-qr-box`) and the picture's largest side inside its border.
const BOX: f32 = 260.0;
const CODE: f32 = 256.0;
/// The width of the size field (`.w-sm`) and the gap between the code buttons (`.g6`).
const SIZE_WIDTH: f32 = 110.0;
const ACTION_GAP: f32 = 6.0;

/// Everything the window is drawn with.
pub struct Draw<'a> {
    /// Theme and translations.
    pub look: Look<'a>,
    /// What to show.
    pub view: &'a QrView,
    /// The uploaded code picture.
    pub texture: Option<&'a TextureHandle>,
}

/// A small button with its glyph.
fn get_button<'a>(id: &'a str, label: &'a str, icon: Icon, enabled: bool) -> ButtonSpec<'a> {
    ButtonSpec {
        id,
        label,
        icon: Some(icon),
        hint: None,
        variant: ButtonVariant::Default,
        active: false,
        enabled,
        height: H_SM,
    }
}

/// Draws `spec`; a click reports `action`.
fn render_push(
    ui: &mut Ui,
    draw: &Draw<'_>,
    out: &mut Vec<QrAction>,
    spec: &ButtonSpec<'_>,
    action: QrAction,
) {
    // Only a click reports
    if button_ex(ui, draw.look.theme, spec).clicked() {
        out.push(action);
    }
}

/// The three scan buttons of the toolbar.
fn render_toolbar(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<QrAction>) {
    let buttons = [
        (
            "s-qr-scan-screen",
            "qr-scan-screen",
            Icon::ScanLine,
            QrAction::ScanScreen,
        ),
        (
            "s-qr-scan-region",
            "qr-scan-region",
            Icon::Scan,
            QrAction::ScanRegion,
        ),
        (
            "s-qr-scan-image",
            "qr-scan-image",
            Icon::Image,
            QrAction::ScanImage,
        ),
    ];
    // Left to right in the bar
    for (id, key, icon, action) in buttons {
        let label = draw.look.i18n.tr(key);
        let spec = get_button(id, &label, icon, true);
        render_push(ui, draw, out, &spec, action);
    }
}

/// The content box, six rows with the browser's grip.
fn render_content(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<QrAction>) {
    let label = draw.look.i18n.tr("qr-content");
    let spec = TextAreaSpec {
        id: "s-qr-content",
        label: &label,
        hint: "",
        rows: 6,
        read_only: false,
        mono: false,
        enabled: true,
        width: ui.available_width(),
    };
    let mut text = draw.view.text.clone();
    // An edit reports the whole new text
    if text_area(ui, draw.look.theme, &spec, &mut text).changed() {
        out.push(QrAction::Text(text));
    }
}

/// The size field, in pixels.
fn render_size(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<QrAction>) {
    let label = draw.look.i18n.tr("qr-size");
    let spec = NumberFieldSpec {
        id: "s-qr-size",
        label: &label,
        min: 0.0,
        max: 2048.0,
        step: 64.0,
        enabled: true,
        width: SIZE_WIDTH,
        suffix: Some("px"),
    };
    let mut size = draw.view.size;
    // An edit reports the new number
    if number_field(ui, draw.look.theme, &spec, &mut size).changed() {
        out.push(QrAction::Size(size));
    }
}

/// The content box with its hint, the size row and the status line.
fn render_inputs(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<QrAction>) {
    let content = draw.look.i18n.tr("qr-content");
    let hint = draw.look.i18n.tr("qr-placeholder");
    field(ui, draw.look.theme, &content, Some(&hint), |ui| {
        render_content(ui, draw, out);
    });
    // The size has its label beside it
    let size = draw.look.i18n.tr("qr-size");
    tool_row(ui, draw.look.theme, &size, |ui| render_size(ui, draw, out));
    render_muted(ui, draw.look, "s-qr-status", &draw.view.status);
}

/// The code on the white square (a code needs a light quiet zone in both themes).
fn render_code(ui: &mut Ui, draw: &Draw<'_>, texture: &TextureHandle, boxed: Rect) {
    let picture = egui::Image::new(texture).fit_to_exact_size(Vec2::splat(CODE));
    let image = ui.put(boxed.shrink((BOX - CODE) / 2.0), picture);
    a11y::annotate(ui.ctx(), &image, "s-qr-preview");
    a11y::set_label(ui.ctx(), &image, &draw.look.i18n.tr("qr-preview-alt"));
}

/// The words in the square that say what to do without a code.
fn render_placeholder(ui: &mut Ui, draw: &Draw<'_>, boxed: Rect) {
    let text = draw.look.i18n.tr("qr-empty");
    let ink = draw.look.theme.palette().text_secondary;
    // 12 px secondary words, in the middle of the square
    let words = egui::Label::new(RichText::new(&text).size(12.0).color(ink));
    let label = ui.put(boxed, words);
    a11y::annotate(ui.ctx(), &label, "s-qr-empty");
    a11y::set_label(ui.ctx(), &label, &text);
}

/// The white square with the code, or with the placeholder.
fn render_preview(ui: &mut Ui, draw: &Draw<'_>) {
    let (boxed, _) = ui.allocate_exact_size(Vec2::splat(BOX), Sense::hover());
    let line = Stroke::new(1.0, draw.look.theme.palette().border);
    ui.painter()
        .rect(boxed, RADIUS_SM, Color32::WHITE, line, StrokeKind::Inside);
    // A code with its texture is shown; anything else shows the placeholder
    match (draw.view.has_code, draw.texture) {
        (true, Some(texture)) => render_code(ui, draw, texture, boxed),
        _ => render_placeholder(ui, draw, boxed),
    }
}

/// Copy, Save and Upload of the code, in the middle of the column.
fn render_code_actions(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<QrAction>) {
    let on = draw.view.has_code;
    let words = ["qr-copy", "qr-save", "qr-upload"].map(|key| draw.look.i18n.tr(key));
    let copy = get_button("s-qr-copy", &words[0], Icon::Copy, on);
    let save = get_button("s-qr-save", &words[1], Icon::Save, on);
    let upload = get_button("s-qr-upload", &words[2], Icon::CloudUpload, on);
    let buttons = [
        (copy, QrAction::Copy),
        (save, QrAction::Save),
        (upload, QrAction::Upload),
    ];
    // Half of what the buttons leave goes before them
    let taken: f32 = buttons.iter().map(|(spec, _)| measure_button_ex(ui, spec)).sum();
    let lead = (ui.available_width() - taken - 2.0 * ACTION_GAP) / 2.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = ACTION_GAP;
        ui.add_space(lead.max(0.0));
        // In reading order
        for (spec, action) in buttons {
            render_push(ui, draw, out, &spec, action);
        }
    });
}

/// The code column: the square over its buttons.
fn render_code_column(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<QrAction>) {
    ui.vertical_centered(|ui| render_preview(ui, draw));
    render_code_actions(ui, draw, out);
}

/// The window has a toolbar, a middle and a right column; the other parts are unused.
fn render_part(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<QrAction>, part: ToolPart) {
    // One area per part
    match part {
        ToolPart::Toolbar => render_toolbar(ui, draw, out),
        ToolPart::Centre => render_inputs(ui, draw, out),
        ToolPart::Right => render_code_column(ui, draw, out),
        ToolPart::Left | ToolPart::Footer => {}
    }
}

/// Draws the whole window and returns what the user asked for.
pub fn show_qr(ui: &mut Ui, draw: &Draw<'_>) -> Vec<QrAction> {
    let mut out = Vec::new();
    // A toolbar over two columns
    let spec = ToolSpec {
        id: "s-qr",
        toolbar: Some(H_SM),
        left: None,
        right: Some(SIDE),
        footer: false,
        main: MAIN,
    };
    tool_frame(ui, draw.look.theme, &spec, |ui, part| {
        render_part(ui, draw, &mut out, part);
    });
    out
}
