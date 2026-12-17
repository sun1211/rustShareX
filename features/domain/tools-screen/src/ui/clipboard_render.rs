//! Drawing of the clipboard viewer (S-TOOL-26): two panes, the formats on the clipboard at the left and the preview of the chosen one at
//! the right. Every branch is one `render_*` call (convention §8); what to show was decided in `clipboard_model`.
//!
//! Original: `ClipboardViewerWindow`. Ported from `$TS clipboard-monitor-windows.tsx`.

use super::clipboard_model::{Body, ClipboardAction, ClipboardView};
use super::widgets::{Look, render_failure_line, render_styled};
use egui::{Align, Layout, RichText, Sense, TextureHandle, Ui, Vec2, vec2};
use sx_contracts::message::MessageArg;
use sx_ui_kit::a11y;
use sx_ui_kit::fonts;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::H_SM;
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, ListRow, Pane, TextAreaSpec, ToolPart, ToolSpec, badge, button_ex,
    empty_block, flush_mono_list_box, text_area_short, tool_frame,
};

/// The left pane (`.tool-side.tool-side-left`): 320 px wide, 16 px of padding, 12 px between its parts; the right pane (`.tool-main.p16.g8`).
const SIDE: Pane = Pane {
    width: 320.0,
    pad: 16,
    gap: 12.0,
};
const MAIN: Pane = Pane {
    width: 0.0,
    pad: 16,
    gap: 8.0,
};
/// The height of the heading's row at the left (the count pill is its tallest part) and of the header's row at the right (the title
/// over the detail: 18 + 16 px).
const HEAD_ROW: f32 = 22.0;
const TITLE_ROW: f32 = 34.0;
/// The lines of the title (`.medium` on the body line) and of the detail (`.small`).
const TITLE_LINE: f32 = 18.0;
const DETAIL_LINE: f32 = 16.0;
/// The height of the text box (`<textarea>` of two rows without a minimum).
const TEXT_HEIGHT: f32 = 38.0;
/// What the note of an empty list takes under the list, with the gap before it (`.empty`: 32 + 20 + 8 + 18 + 32 px).
const NONE_ROOM: f32 = 110.0;
/// The space above and below a message in place of the preview (`.empty { padding: 32px 16px }`).
const MESSAGE_PAD: f32 = 32.0;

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
fn get_count_text(draw: &Draw<'_>) -> String {
    let count = MessageArg::Int(draw.view.formats.len() as i64);
    draw.look.i18n.tr_args("cv-count", &[("n", count)], None)
}

/// The heading of the formats (`.heading`).
fn render_heading(ui: &mut Ui, draw: &Draw<'_>) {
    let text = draw.look.i18n.tr("cv-formats");
    let words = RichText::new(&text)
        .font(fonts::font(15.0, 600))
        .line_height(Some(20.0))
        .color(draw.look.theme.palette().text);
    render_styled(ui, "cv-heading-formats", &text, words);
}

/// The count pill (`.badge`).
fn render_count(ui: &mut Ui, draw: &Draw<'_>) {
    let text = get_count_text(draw);
    let pill = badge(ui, draw.look.theme, "cv-count", &text);
    // The words are the node's name, as the other windows' texts are
    a11y::set_label(ui.ctx(), &pill, &text);
}

/// The heading at the left of its row and the count pill at the right.
fn render_formats_head(ui: &mut Ui, draw: &Draw<'_>) {
    let size = vec2(ui.available_width(), HEAD_ROW);
    ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
        render_heading(ui, draw);
        // The pill sits at the right end of the row
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| render_count(ui, draw));
    });
}

/// The glyph of a format.
fn get_format_icon(id: &str) -> Icon {
    // Text, files and (anything else) pictures
    match id {
        "text" => Icon::FileText,
        "files" => Icon::Folder,
        _ => Icon::Image,
    }
}

/// The format list: one monospace row per format, flush with the frame.
fn render_formats(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ClipboardAction>) {
    let ids: Vec<String> = draw
        .view
        .formats
        .iter()
        .map(|f| format!("cv-format-{}", f.0))
        .collect();
    let rows: Vec<ListRow<'_>> = draw
        .view
        .formats
        .iter()
        .zip(&ids)
        .map(|(f, id)| ListRow {
            id,
            label: f.1,
            icon: Some(get_format_icon(f.0)),
            rule: false,
            detail: None,
        })
        .collect();
    let label = draw.look.i18n.tr("cv-formats");
    let picked = flush_mono_list_box(
        ui,
        draw.look.theme,
        ("cv-formats", &label),
        &rows,
        draw.view.selected,
    );
    // A click on another format chooses it
    if let Some(index) = picked.filter(|i| Some(*i) != draw.view.selected) {
        out.push(ClipboardAction::Choose(index));
    }
}

/// How high the list is: the room the pane has, less the note under it when the clipboard holds nothing.
fn get_list_height(ui: &Ui, draw: &Draw<'_>) -> f32 {
    // The note of an empty clipboard takes its room from the list
    match draw.view.formats.is_empty() {
        true => (ui.available_height() - NONE_ROOM).max(0.0),
        false => ui.available_height(),
    }
}

/// The list in the room that is left.
fn render_list(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ClipboardAction>) {
    let size = vec2(ui.available_width(), get_list_height(ui, draw));
    ui.allocate_ui_with_layout(size, Layout::top_down(Align::Min), |ui| {
        render_formats(ui, draw, out);
    });
}

/// The note under an empty list.
fn render_none(ui: &mut Ui, draw: &Draw<'_>) {
    // Only an empty clipboard shows it
    if draw.view.formats.is_empty() {
        empty_block(
            ui,
            draw.look.theme,
            "cv-none",
            Icon::ClipboardX,
            &draw.look.i18n.tr("cv-none"),
            "",
        );
    }
}

/// The left pane: the heading with its count, the list and the note of an empty clipboard.
fn render_side(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ClipboardAction>) {
    // Top to bottom, as the old pane lists them
    render_formats_head(ui, draw);
    render_list(ui, draw, out);
    render_none(ui, draw);
}

/// The detail line under the title.
fn get_detail_text(draw: &Draw<'_>) -> String {
    // Nothing chosen, nothing to preview, or the format's own detail
    match (&draw.view.detail, draw.view.unavailable) {
        (None, _) => draw.look.i18n.tr("cv-select"),
        (Some(_), true) => draw.look.i18n.tr("cv-unavailable"),
        (Some(detail), false) => detail.clone(),
    }
}

/// The title (`.medium`) over the detail (`.small.muted`), as one column as high as the row.
fn render_titles(ui: &mut Ui, draw: &Draw<'_>) {
    let p = draw.look.theme.palette();
    let title = draw
        .view
        .title
        .map_or_else(|| draw.look.i18n.tr("cv-heading"), str::to_owned);
    let detail = get_detail_text(draw);
    ui.vertical(|ui| {
        // The two lines touch each other
        ui.spacing_mut().item_spacing.y = 0.0;
        let words = RichText::new(&title)
            .font(fonts::font(13.0, 500))
            .line_height(Some(TITLE_LINE))
            .color(p.text);
        render_styled(ui, "cv-title", &title, words);
        let small = RichText::new(&detail)
            .size(12.0)
            .line_height(Some(DETAIL_LINE))
            .color(p.text_secondary);
        render_styled(ui, "cv-detail", &detail, small);
    });
}

/// A small button with its glyph; a click reports `action`.
fn render_push(
    ui: &mut Ui,
    draw: &Draw<'_>,
    out: &mut Vec<ClipboardAction>,
    (id, key): (&str, &str),
    (icon, variant): (Icon, ButtonVariant),
    action: ClipboardAction,
) {
    let label = draw.look.i18n.tr(key);
    let spec = ButtonSpec {
        id,
        label: &label,
        icon: Some(icon),
        hint: None,
        variant,
        active: false,
        enabled: true,
        height: H_SM,
    };
    // A click reports the action
    if button_ex(ui, draw.look.theme, &spec).clicked() {
        out.push(action);
    }
}

/// Refresh and Clear at the right end of the header, 8 px apart; the first one drawn is the right-most.
fn render_buttons(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ClipboardAction>) {
    // Right to left: Clear (danger), then Refresh
    let clear = (Icon::Eraser, ButtonVariant::Danger);
    render_push(
        ui,
        draw,
        out,
        ("cv-clear", "cv-clear"),
        clear,
        ClipboardAction::Clear,
    );
    let refresh = (Icon::RefreshCw, ButtonVariant::Default);
    render_push(
        ui,
        draw,
        out,
        ("cv-refresh", "cv-refresh"),
        refresh,
        ClipboardAction::Refresh,
    );
}

/// The header: the titles and, at the right end, the two buttons.
fn render_header(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ClipboardAction>) {
    // The titles at the left, the buttons pushed to the right end of the same row
    let size = vec2(ui.available_width(), TITLE_ROW);
    ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
        render_titles(ui, draw);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            render_buttons(ui, draw, out)
        });
    });
}

/// The text preview: a read-only monospace box of two rows.
fn render_text_body(ui: &mut Ui, draw: &Draw<'_>, text: &str) {
    let mut shown = text.to_owned();
    let label = draw.look.i18n.tr("cv-heading");
    let spec = TextAreaSpec {
        id: "cv-text",
        label: &label,
        hint: "",
        rows: 2,
        read_only: true,
        mono: true,
        enabled: true,
        width: ui.available_width(),
    };
    text_area_short(ui, draw.look.theme, &spec, TEXT_HEIGHT, &mut shown);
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

/// A message in place of the preview (`.empty`): centred in the secondary colour with 32 px above and below.
fn render_message(ui: &mut Ui, draw: &Draw<'_>, text: &str) {
    // The words between two 32 px spaces, centred
    let ink = draw.look.theme.palette().text_secondary;
    ui.vertical_centered(|ui| {
        ui.add_space(MESSAGE_PAD);
        render_styled(ui, "cv-message", text, RichText::new(text).size(13.0).color(ink));
        ui.add_space(MESSAGE_PAD);
    });
}

/// A failure in place of the preview.
fn render_failure(ui: &mut Ui, draw: &Draw<'_>, reason: &str) {
    render_failure_line(ui, &draw.look, "cv-message", reason);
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

/// The right pane: the header, then the preview of the chosen format.
fn render_preview(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ClipboardAction>) {
    render_header(ui, draw, out);
    render_body(ui, draw);
}

/// One part of the frame.
fn render_part(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ClipboardAction>, part: ToolPart) {
    // The window has a left pane and a middle
    match part {
        ToolPart::Left => render_side(ui, draw, out),
        ToolPart::Centre => render_preview(ui, draw, out),
        ToolPart::Toolbar | ToolPart::Right | ToolPart::Footer => {}
    }
}

/// Draws the window and returns what the user did.
pub fn show_clipboard(ui: &mut Ui, draw: &Draw<'_>) -> Vec<ClipboardAction> {
    let mut out = Vec::new();
    // The window shows its own state through one root node
    let rect = ui.max_rect();
    let root = ui.interact(rect, ui.scope_id().with("s-tool-26"), Sense::hover());
    a11y::annotate(ui.ctx(), &root, "s-tool-26");
    // Two panes side by side
    let spec = ToolSpec {
        id: "cv",
        toolbar: None,
        left: Some(SIDE),
        right: None,
        footer: false,
        main: MAIN,
    };
    tool_frame(ui, draw.look.theme, &spec, |ui, part| {
        render_part(ui, draw, &mut out, part);
    });
    out
}
