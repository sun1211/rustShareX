//! Drawing of the Analyze image window (S-TOOL-13). Every branch is one `render_*` call; what to show is decided in
//! `analyze_model` (convention §8).

use super::analyze_model::{AnalyzeAction, AnalyzeView};
use super::widgets::{Choice, Field, Look, Push, measure_push, render_area, render_push, render_select};
use egui::{
    Align, Layout, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, TextureHandle, Ui, WidgetInfo, vec2,
};
use sx_ui_kit::a11y;
use sx_ui_kit::fonts;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::{H_SM, RADIUS_SM};
use sx_ui_kit::widgets::{
    Pane, StatusKind, TextAreaSpec, TextKind, ToolPart, ToolSpec, banner, checker_cells, field,
    text_area_filling, tool_frame,
};

/// The left column (`.tool-analyze-left`) and the answer column (`.tool-main`).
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
/// The height of the picture's frame (`.tool-analyze-preview`).
const PICTURE_HEIGHT: f32 = 180.0;
/// The gap in the header rows (`.h.g8`) and between the three buttons of the answer's header (`.h.g6`).
const NAME_GAP: f32 = 8.0;
const BUTTON_GAP: f32 = 6.0;
/// What a banner under the box takes: its 40 px and the 8 px gap before it.
const BANNER_ROOM: f32 = 48.0;
/// What the time line under the box takes: its 18 px line and the gap before it.
const ELAPSED_ROOM: f32 = 26.0;
/// The least the answer box is high.
const RESULT_MIN: f32 = 80.0;

/// Everything the window is drawn with.
pub struct Draw<'a> {
    /// Theme and translations.
    pub look: Look<'a>,
    /// What to show.
    pub view: &'a AnalyzeView,
    /// The uploaded picture.
    pub texture: Option<&'a TextureHandle>,
}

/// A small button with its glyph.
fn get_small(icon: Icon, enabled: bool) -> Push {
    Push {
        icon: Some(icon),
        primary: false,
        enabled,
        small: true,
        width: 0.0,
    }
}

/// The picture's name, as much of it as fits (`.medium.grow.ellipsis`).
fn render_name(ui: &mut Ui, draw: &Draw<'_>, width: f32) {
    // The name keeps the middle line of the row and is cut with an ellipsis
    let row = Layout::left_to_right(Align::Center);
    ui.allocate_ui_with_layout(vec2(width, H_SM), row, |ui| {
        // The box keeps its width whatever the name is, so that the buttons stay at the right edge
        ui.set_min_width(width);
        let ink = draw.look.theme.palette().text;
        let words = RichText::new(&draw.view.name)
            .font(fonts::font(13.0, 500))
            .color(ink);
        let label = ui.add(egui::Label::new(words).truncate());
        a11y::annotate(ui.ctx(), &label, "s-ai-name");
        a11y::set_label(ui.ctx(), &label, &draw.view.name);
    });
}

/// The header of the left column: the name, then the two pick buttons.
fn render_pickers(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<AnalyzeAction>) {
    let idle = !draw.view.busy;
    let region = get_small(Icon::Scan, idle);
    let image = get_small(Icon::Image, idle);
    // The buttons keep their own width; the name takes what is left
    let taken = measure_push(ui, &draw.look, ("s-ai-region", "ai-region"), region)
        + measure_push(ui, &draw.look, ("s-ai-image", "ai-image"), image)
        + 2.0 * NAME_GAP;
    // The row is as high as its small buttons, its parts on the middle line
    let size = vec2(ui.available_width(), H_SM);
    ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = NAME_GAP;
        render_name(ui, draw, (ui.available_width() - taken).max(0.0));
        let region_id = ("s-ai-region", "ai-region");
        render_push(ui, &draw.look, out, region_id, region, AnalyzeAction::Region);
        let image_id = ("s-ai-image", "ai-image");
        render_push(ui, &draw.look, out, image_id, image, AnalyzeAction::Image);
    });
}

/// The words in the middle of the empty frame.
fn render_hint(ui: &mut Ui, draw: &Draw<'_>, area: Rect) {
    // 12 px tertiary words, in the middle of the frame
    let text = draw.look.i18n.tr("ai-hint");
    let ink = draw.look.theme.palette().text_tertiary;
    let words = egui::Label::new(RichText::new(&text).size(12.0).color(ink));
    let label = ui.put(area, words);
    a11y::annotate(ui.ctx(), &label, "s-ai-hint");
    a11y::set_label(ui.ctx(), &label, &text);
}

/// The loaded picture in the middle of `area`, shrunk when it does not fit, never enlarged.
fn render_texture(ui: &Ui, draw: &Draw<'_>, area: Rect) {
    // Nothing is painted until the texture is there
    let Some(texture) = draw.texture else {
        return;
    };
    let full = texture.size_vec2();
    let share = (area.width() / full.x).min(area.height() / full.y).min(1.0);
    let target = Rect::from_center_size(area.center(), full * share);
    let whole = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    ui.painter()
        .image(texture.id(), target, whole, egui::Color32::WHITE);
}

/// The checker board of a picture, starting inside the border.
fn render_checker(ui: &Ui, draw: &Draw<'_>, rect: Rect) {
    let palette = draw.look.theme.palette();
    // Two colours in turn, as under every preview
    for (cell, second) in checker_cells(rect.shrink(1.0)) {
        let fill = [palette.checker_a, palette.checker_b][usize::from(second)];
        ui.painter().rect_filled(cell, 0.0, fill);
    }
}

/// What fills the frame: the picture on the checker board, or the hint on the inset.
fn render_frame_content(ui: &mut Ui, draw: &Draw<'_>, rect: Rect) {
    // A picture has the board; the empty frame has its hint
    match draw.view.has_picture {
        true => render_loaded(ui, draw, rect),
        false => render_hint(ui, draw, rect),
    }
}

/// A loaded picture on its checker board.
fn render_loaded(ui: &mut Ui, draw: &Draw<'_>, rect: Rect) {
    // The board first, the picture over it
    render_checker(ui, draw, rect);
    render_texture(ui, draw, rect);
}

/// The frame of the picture: a 180 px box with a 1 px border.
fn render_picture(ui: &mut Ui, draw: &Draw<'_>) {
    let p = draw.look.theme.palette();
    let size = vec2(ui.available_width(), PICTURE_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let name = draw.look.i18n.tr("ai-picture");
    response.widget_info(|| WidgetInfo::labeled(egui::accesskit::Role::Image, true, &name));
    a11y::annotate(ui.ctx(), &response, "s-ai-picture");
    a11y::set_label(ui.ctx(), &response, &name);
    // The inset is the empty frame; a picture covers it with the board
    ui.painter().rect_filled(rect, RADIUS_SM, p.bg_inset);
    render_frame_content(ui, draw, rect);
    let line = Stroke::new(1.0, p.border);
    ui.painter()
        .rect_stroke(rect, RADIUS_SM, line, StrokeKind::Inside);
}

/// The preset prompts picker.
fn render_preset(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<AnalyzeAction>) {
    let label = draw.look.i18n.tr("ai-preset");
    let choice = Choice {
        id: "s-ai-preset",
        label: &label,
        options: &draw.view.presets,
        selected: Some(0),
        placeholder: "",
        enabled: true,
        width: ui.available_width(),
    };
    render_select(ui, &draw.look, out, &choice, AnalyzeAction::Preset);
}

/// The prompt box, three rows with the browser's grip.
fn render_prompt(ui: &mut Ui, draw: &Draw<'_>, prompt: &mut String) {
    let label = draw.look.i18n.tr("ai-prompt");
    let field = Field {
        id: "s-ai-prompt",
        label: &label,
        hint: "",
        kind: TextKind::Multiline,
        enabled: true,
        width: ui.available_width(),
    };
    render_area(ui, &draw.look, &field, 3, false, prompt);
}

/// The left column's rows: header, picture, the prompt's list and box, then Analyze.
fn render_side_rows(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<AnalyzeAction>, prompt: &mut String) {
    render_pickers(ui, draw, out);
    render_picture(ui, draw);
    let title = draw.look.i18n.tr("ai-prompt");
    // The list has the word "Prompt" above it
    field(ui, draw.look.theme, &title, None, |ui| {
        render_preset(ui, draw, out)
    });
    render_prompt(ui, draw, prompt);
    // Analyze is the accent button, as wide as the column
    let analyze = Push {
        icon: Some(Icon::Sparkles),
        primary: true,
        enabled: draw.view.can_analyze,
        small: false,
        width: ui.available_width(),
    };
    let id = ("s-ai-analyze", "ai-analyze");
    render_push(ui, &draw.look, out, id, analyze, AnalyzeAction::Analyze);
}

/// The left column; it scrolls when the window is lower than its rows (`overflow: auto`).
fn render_side(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<AnalyzeAction>, prompt: &mut String) {
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| render_side_rows(ui, draw, out, prompt));
}

/// The heading of the answer column (15 px, bold).
fn render_title(ui: &mut Ui, draw: &Draw<'_>) {
    // Bold text in the main ink
    let title = draw.look.i18n.tr("ai-result");
    let words = RichText::new(&title)
        .font(fonts::font(15.0, 600))
        .color(draw.look.theme.palette().text);
    let label = ui.label(words);
    a11y::annotate(ui.ctx(), &label, "s-ai-result-title");
    a11y::set_label(ui.ctx(), &label, &title);
}

/// The three buttons of the answer's header, laid out from the right edge.
fn render_header_buttons(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<AnalyzeAction>) {
    // Copy all is the last of the three, so it is drawn first from the right
    ui.spacing_mut().item_spacing.x = BUTTON_GAP;
    let look = &draw.look;
    let copy = get_small(Icon::Copy, draw.view.has_result);
    render_push(ui, look, out, ("s-ai-copy", "ai-copy"), copy, AnalyzeAction::Copy);
    let reload = get_small(Icon::RefreshCw, true);
    render_push(
        ui,
        look,
        out,
        ("s-ai-reload", "ai-reload"),
        reload,
        AnalyzeAction::Reload,
    );
    let options = get_small(Icon::Settings, !draw.view.busy);
    render_push(
        ui,
        look,
        out,
        ("s-ai-options", "ai-options"),
        options,
        AnalyzeAction::Options,
    );
}

/// The answer column's header: Result at the left, its buttons at the right.
fn render_header(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<AnalyzeAction>) {
    // One row as high as a small button, its parts on the middle line
    let size = vec2(ui.available_width(), H_SM);
    ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
        render_title(ui, draw);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            render_header_buttons(ui, draw, out);
        });
    });
}

/// The room under the answer box: a banner while a job runs, one for a failure, the time line after an answer.
fn get_under_room(view: &AnalyzeView) -> f32 {
    let banners = f32::from(u8::from(view.busy)) + f32::from(u8::from(view.error.is_some()));
    banners * BANNER_ROOM + f32::from(u8::from(view.elapsed.is_some())) * ELAPSED_ROOM
}

/// The answer box, taking what the banners under it leave.
fn render_result(ui: &mut Ui, draw: &Draw<'_>, text: &mut String) {
    let label = draw.look.i18n.tr("ai-result");
    let spec = TextAreaSpec {
        id: "s-ai-result",
        label: &label,
        hint: "",
        rows: 12,
        read_only: true,
        mono: false,
        enabled: true,
        width: ui.available_width(),
    };
    let height = (ui.available_height() - get_under_room(draw.view)).max(RESULT_MIN);
    text_area_filling(ui, draw.look.theme, &spec, height, text);
}

/// The time line after an answer (`.small.faint`).
fn render_elapsed(ui: &mut Ui, draw: &Draw<'_>, elapsed: &str) {
    let ink = draw.look.theme.palette().text_tertiary;
    let label = ui.label(RichText::new(elapsed).size(12.0).color(ink));
    a11y::annotate(ui.ctx(), &label, "s-ai-elapsed");
    a11y::set_label(ui.ctx(), &label, elapsed);
}

/// The answer column: header, the running banner, the box, the failure banner and the time.
fn render_main(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<AnalyzeAction>, text: &mut String) {
    render_header(ui, draw, out);
    // The running banner shows only while a job runs
    if draw.view.busy {
        banner(
            ui,
            draw.look.theme,
            "s-ai-busy",
            StatusKind::Info,
            &draw.look.i18n.tr("ai-busy"),
        );
    }
    render_result(ui, draw, text);
    // The failure shows after a failure or without a key
    if let Some(error) = &draw.view.error {
        banner(ui, draw.look.theme, "s-ai-error", StatusKind::Error, error);
    }
    // The time shows after an answer
    if let Some(elapsed) = &draw.view.elapsed {
        render_elapsed(ui, draw, elapsed);
    }
}

/// The window has a left column and a middle; the other parts are unused.
fn render_part(
    ui: &mut Ui,
    draw: &Draw<'_>,
    out: &mut Vec<AnalyzeAction>,
    (prompt, result): (&mut String, &mut String),
    part: ToolPart,
) {
    // One column per part
    match part {
        ToolPart::Left => render_side(ui, draw, out, prompt),
        ToolPart::Centre => render_main(ui, draw, out, result),
        ToolPart::Toolbar | ToolPart::Footer | ToolPart::Right => {}
    }
}

/// The whole window; returns what the user asked for.
pub fn show_analyze(
    ui: &mut Ui,
    draw: &Draw<'_>,
    prompt: &mut String,
    result: &mut String,
) -> Vec<AnalyzeAction> {
    let mut out = Vec::new();
    // Two columns, no bars
    let spec = ToolSpec {
        id: "s-ai",
        toolbar: None,
        left: Some(SIDE),
        right: None,
        footer: false,
        main: MAIN,
    };
    tool_frame(ui, draw.look.theme, &spec, |ui, part| {
        render_part(ui, draw, &mut out, (&mut *prompt, &mut *result), part);
    });
    out
}
