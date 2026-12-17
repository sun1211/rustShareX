//! Drawing of the OCR language pack manager (S-NEW-09): the intro, one card holding the table and the licence under it. Every branch is
//! one `render_*` call (convention §8).
//!
//! Original: `TesseractLanguagePacks`. Ported from: `$TS packages/ui-dom/src/tools/ocr/ocr-packs-window.tsx`.

use super::packs_model::{PackAction, PackRowView, PacksView};
use egui::{
    Align, Layout, Margin, Rect, RichText, Sense, Stroke, Ui, UiBuilder, Vec2, WidgetInfo, accesskit, vec2,
};
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y;
use sx_ui_kit::fonts;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::theme::generated::{H_SM, RADIUS_MD};
use sx_ui_kit::widgets::{ButtonSpec, ButtonVariant, button_ex, classic_scroll_area};

/// Everything the manager is drawn with.
pub struct PacksDraw<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
    /// What to show.
    pub view: &'a PacksView,
}

/// The padding of the window (`.p12`; the old picture has the card 52 px down and the licence 11 px above the bottom) and the space
/// between its three blocks (`.g10`).
const PAD: Margin = Margin {
    left: 12,
    right: 12,
    top: 10,
    bottom: 11,
};
const GAP: f32 = 10.0;
/// The lines of the intro and of the licence (12 px on a 16 px line).
const NOTE_LINE: f32 = 16.0;
/// The header (`th { padding: 8px 12px }` on an 18 px line) and a row (`td { padding: 7px 12px }` round a 28 px button, and its 1 px line).
const HEAD_HEIGHT: f32 = 34.0;
const ROW_HEIGHT: f32 = 43.0;
/// The padding of a cell at its sides and the line of its text (`td` on the body line).
const CELL_PAD: f32 = 12.0;
const CELL_LINE: f32 = 18.0;
/// What a failure line under a status adds to its row (`.err`: 12 px on a 16 px line).
const ERROR_LINE: f32 = 16.0;
/// The widths of the columns after the first (Code, Size, Status, Actions); the language column takes the rest.
const COLUMNS: [f32; 4] = [96.0, 66.0, 137.0, 103.0];
/// The width the classic bar takes from the table.
const BAR: f32 = 15.0;
/// The size and tracking of the header's capitals (`th { font-size: 11px; letter-spacing: .05em }`).
const HEAD_FONT: (f32, f32) = (11.0, 0.55);

/// A text node with a stable id, drawn in `rect` aligned by `align`.
fn render_cell_text(
    ui: &mut Ui,
    draw: &PacksDraw<'_>,
    (id, text): (&str, &str),
    (rect, align): (Rect, Align),
) {
    let mut cell = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::top_down(align)));
    // A cell never wraps (`td { white-space: nowrap }`)
    let label = cell.add(
        egui::Label::new(
            RichText::new(text)
                .size(13.0)
                .line_height(Some(CELL_LINE))
                .color(draw.theme.palette().text),
        )
        .extend(),
    );
    a11y::annotate(ui.ctx(), &label, id);
    a11y::set_label(ui.ctx(), &label, text);
}

/// The reason of a failed download, a failure line under the status.
fn render_row_error(ui: &mut Ui, draw: &PacksDraw<'_>, row: &PackRowView, rect: Rect) {
    // Only a failed download has a reason to show
    if let Some(message) = row.error.as_deref() {
        let mut cell = ui.new_child(UiBuilder::new().max_rect(rect));
        let words = RichText::new(message)
            .size(12.0)
            .line_height(Some(NOTE_LINE))
            .color(draw.theme.palette().error);
        let label = cell.label(words);
        a11y::annotate(ui.ctx(), &label, &format!("s-ocrp-error-{}", row.code));
        a11y::set_label(ui.ctx(), &label, message);
    }
}

/// The Download (accent) or Remove button of a row, at the right end of its cell.
fn render_row_action(
    ui: &mut Ui,
    draw: &PacksDraw<'_>,
    row: &PackRowView,
    (rect, out): (Rect, &mut Vec<PackAction>),
) {
    let label = draw.i18n.tr(row.action_key());
    let id = format!("s-ocrp-{}-{}", row.action_id(), row.code);
    // A pack that can be downloaded gets the accent
    let variant = match row.installed {
        true => ButtonVariant::Default,
        false => ButtonVariant::Primary,
    };
    let spec = ButtonSpec {
        id: &id,
        label: &label,
        icon: None,
        hint: None,
        variant,
        active: false,
        enabled: !row.busy,
        height: H_SM,
    };
    let mut cell = ui.new_child(
        UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::right_to_left(Align::Center)),
    );
    // A click asks for the row's action
    if button_ex(&mut cell, draw.theme, &spec).clicked() {
        out.push(row.action());
    }
}

/// The five cells of a row inside `row`, from the language at the left to the button at the right.
fn get_cells(row: Rect) -> [Rect; 5] {
    let language = row.width() - COLUMNS.iter().sum::<f32>();
    let mut left = row.left();
    let mut next = |width: f32| {
        let cell = Rect::from_min_size(egui::pos2(left, row.top()), vec2(width, row.height()));
        left += width;
        cell
    };
    // Language, Code, Size, Status, Actions
    [
        next(language),
        next(COLUMNS[0]),
        next(COLUMNS[1]),
        next(COLUMNS[2]),
        next(COLUMNS[3]),
    ]
}

/// A cell's box without its padding.
fn get_inner(cell: Rect) -> Rect {
    cell.shrink2(vec2(CELL_PAD, 0.0))
}

/// The height of a row: a failure line makes it taller.
fn get_row_height(row: &PackRowView) -> f32 {
    // A failed download shows its reason under the status
    match row.error {
        Some(_) => ROW_HEIGHT + ERROR_LINE,
        None => ROW_HEIGHT,
    }
}

/// The line under a row (`td { border-bottom: 1px solid <border at 60 %> }`) and the hover fill.
fn render_row_frame(ui: &mut Ui, draw: &PacksDraw<'_>, rect: Rect, hovered: bool) {
    let p = draw.theme.palette();
    // The pointer over a row lights it
    if hovered {
        ui.painter().rect_filled(rect, 0.0, p.control_hover);
    }
    ui.painter().hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        Stroke::new(1.0, p.border.gamma_multiply(0.6)),
    );
}

/// One row of the table: the cells, then the button over them.
fn render_row(
    ui: &mut Ui,
    draw: &PacksDraw<'_>,
    row: &PackRowView,
    (width, out): (f32, &mut Vec<PackAction>),
) {
    let (rect, response) = ui.allocate_exact_size(vec2(width, get_row_height(row)), Sense::hover());
    render_row_frame(ui, draw, rect, response.hovered());
    let cells = get_cells(rect);
    // The text cells sit 7 px under the row's top on the 18 px line
    let text = |cell: Rect| {
        Rect::from_min_size(
            get_inner(cell).min + vec2(0.0, 12.0),
            vec2(get_inner(cell).width(), 18.0),
        )
    };
    render_cell_text(
        ui,
        draw,
        (&format!("s-ocrp-row-{}", row.code), &row.name),
        (text(cells[0]), Align::Min),
    );
    render_cell_text(
        ui,
        draw,
        (&format!("s-ocrp-code-{}", row.code), &row.code),
        (text(cells[1]), Align::Min),
    );
    render_cell_text(
        ui,
        draw,
        (&format!("s-ocrp-size-{}", row.code), &row.size),
        (text(cells[2]), Align::Max),
    );
    let status = row.status_text(draw.i18n);
    render_cell_text(
        ui,
        draw,
        (&format!("s-ocrp-status-{}", row.code), &status),
        (text(cells[3]), Align::Min),
    );
    render_row_error(
        ui,
        draw,
        row,
        Rect::from_min_size(
            text(cells[3]).min + vec2(0.0, 18.0),
            vec2(cells[3].width() - CELL_PAD, ERROR_LINE),
        ),
    );
    render_row_action(ui, draw, row, (get_inner(cells[4]), out));
}

/// One header cell: the words in capitals, named by the words as they are written.
fn render_head_cell(
    ui: &mut Ui,
    draw: &PacksDraw<'_>,
    (id, key): (&str, &str),
    (rect, align): (Rect, Align),
) {
    let text = draw.i18n.tr(key);
    let mut cell = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::top_down(align)));
    let words = RichText::new(text.to_uppercase())
        .font(fonts::font(HEAD_FONT.0, 600))
        .extra_letter_spacing(HEAD_FONT.1)
        .line_height(Some(18.0))
        .color(draw.theme.palette().text_tertiary);
    // A head cell never wraps either
    let label = cell.add(egui::Label::new(words).extend());
    a11y::annotate(ui.ctx(), &label, id);
    a11y::set_label(ui.ctx(), &label, &text);
}

/// The Actions column has a heading for screen readers only (`.sr-only`): a node, nothing painted.
fn render_actions_head(ui: &mut Ui, draw: &PacksDraw<'_>, rect: Rect) {
    let text = draw.i18n.tr("ocrp-actions");
    let response = ui.interact(
        Rect::from_min_size(rect.min, Vec2::splat(1.0)),
        ui.scope_id().with("s-ocrp-head-actions"),
        Sense::hover(),
    );
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::ColumnHeader, true, &text));
    a11y::annotate(ui.ctx(), &response, "s-ocrp-head-actions");
}

/// The header of the table (`th`): the panel colour, a 1 px line under it.
fn render_header(ui: &mut Ui, draw: &PacksDraw<'_>, width: f32) {
    let p = draw.theme.palette();
    let (rect, _) = ui.allocate_exact_size(vec2(width, HEAD_HEIGHT), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, p.bg_panel);
    ui.painter()
        .hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, p.border));
    let cells = get_cells(rect);
    // The head words sit 8 px under the top, 12 px in from their column
    let words = |cell: Rect| {
        Rect::from_min_size(
            get_inner(cell).min + vec2(0.0, 8.0),
            vec2(get_inner(cell).width(), 18.0),
        )
    };
    render_head_cell(
        ui,
        draw,
        ("s-ocrp-head-language", "ocrp-language"),
        (words(cells[0]), Align::Min),
    );
    render_head_cell(
        ui,
        draw,
        ("s-ocrp-head-code", "ocrp-code"),
        (words(cells[1]), Align::Min),
    );
    render_head_cell(
        ui,
        draw,
        ("s-ocrp-head-size", "ocrp-size"),
        (words(cells[2]), Align::Max),
    );
    render_head_cell(
        ui,
        draw,
        ("s-ocrp-head-status", "ocrp-status"),
        (words(cells[3]), Align::Min),
    );
    render_actions_head(ui, draw, cells[4]);
}

/// The loading line that stands in for the rows.
fn render_loading(ui: &mut Ui, draw: &PacksDraw<'_>, width: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, ROW_HEIGHT), Sense::hover());
    let words = Rect::from_min_size(
        rect.min + vec2(CELL_PAD, 12.0),
        vec2(width - 2.0 * CELL_PAD, 18.0),
    );
    render_cell_text(
        ui,
        draw,
        ("s-ocrp-loading", &draw.i18n.tr("ocrp-loading")),
        (words, Align::Min),
    );
}

/// The rows (or the loading line) in the room under the header, with the classic bar when they are more than it holds.
fn render_rows(ui: &mut Ui, draw: &PacksDraw<'_>, (room, width): (f32, f32), out: &mut Vec<PackAction>) {
    classic_scroll_area(ui, draw.theme, room, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        // Listing the packs has not finished: one line stands in for the rows
        if draw.view.loading {
            render_loading(ui, draw, width);
        }
        // One row per pack
        for row in &draw.view.rows {
            render_row(ui, draw, row, (width, out));
        }
    });
}

/// How wide the table is: the card's inner width, less the bar's track when the rows overflow.
fn get_table_width(draw: &PacksDraw<'_>, (inner, room): (f32, f32)) -> f32 {
    let height: f32 = draw.view.rows.iter().map(get_row_height).sum();
    // A bar's track takes its width from the table
    match height > room {
        true => inner - BAR,
        false => inner,
    }
}

/// The card with the header and the rows, `height` high (`.scroll.grow.card` with no padding).
fn render_card(ui: &mut Ui, draw: &PacksDraw<'_>, height: f32, out: &mut Vec<PackAction>) {
    let p = draw.theme.palette();
    let outer = ui.available_width();
    egui::Frame::new()
        .fill(p.bg_card)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(RADIUS_MD)
        .show(ui, |ui| {
            // The card is as wide and as high as it is told; its parts touch
            ui.set_width(outer - 2.0);
            ui.set_min_height(height - 2.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            let room = (height - 2.0 - HEAD_HEIGHT).max(0.0);
            let width = get_table_width(draw, (outer - 2.0, room));
            render_header(ui, draw, width);
            render_rows(ui, draw, (room, width), out);
        });
}

/// A note of the window (the intro, the licence): 12 px on a 16 px line.
fn render_note(ui: &mut Ui, draw: &PacksDraw<'_>, (id, key): (&str, &str), ink: egui::Color32) {
    let text = draw.i18n.tr(key);
    let label = ui.label(
        RichText::new(&text)
            .size(12.0)
            .line_height(Some(NOTE_LINE))
            .color(ink),
    );
    a11y::annotate(ui.ctx(), &label, id);
    a11y::set_label(ui.ctx(), &label, &text);
}

/// How high the licence is when it wraps in the window's width.
fn measure_licence(ui: &Ui, draw: &PacksDraw<'_>) -> f32 {
    let words = egui::WidgetText::from(
        RichText::new(draw.i18n.tr("ocrp-licence"))
            .size(12.0)
            .line_height(Some(NOTE_LINE)),
    );
    words
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Wrap),
            ui.available_width(),
            egui::TextStyle::Body,
        )
        .size()
        .y
}

/// The body: the intro, the card taking the room that is left, and the licence.
fn render_body(ui: &mut Ui, draw: &PacksDraw<'_>) -> Vec<PackAction> {
    let mut out = Vec::new();
    ui.spacing_mut().item_spacing.y = GAP;
    let p = draw.theme.palette();
    render_note(ui, draw, ("s-ocrp-intro", "ocrp-intro"), p.text_secondary);
    // The licence keeps its own height under the card
    let licence = measure_licence(ui, draw);
    let height = (ui.available_height() - licence - GAP).max(HEAD_HEIGHT + ROW_HEIGHT);
    render_card(ui, draw, height, &mut out);
    render_note(ui, draw, ("s-ocrp-licence", "ocrp-licence"), p.text_tertiary);
    out
}

/// The pack manager. Returns what the user asked for.
pub fn show_packs(ui: &mut Ui, draw: &PacksDraw<'_>) -> Vec<PackAction> {
    // 12 px of padding round the three blocks
    egui::Frame::new()
        .inner_margin(PAD)
        .show(ui, |ui| render_body(ui, draw))
        .inner
}
