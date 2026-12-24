//! Pickers of the editor: a grid of labelled cells (choices, emoji), a row of colour swatches and the colour panel that
//! combines swatches, recent colours, a hex box and an opacity slider. Colours and states come from the caller
//! (convention §8: no decisions in the drawing code).

use super::look::{self, ButtonVariant};
use super::{
    MenuEntry, SliderSpec, TextFieldSpec, TextKind, button_min_width, menu_list, slider, text_field,
};
use crate::a11y;
use crate::icons::Icon;
use crate::theme::Theme;
use crate::theme::generated::{RADIUS_MD, SPACE_8, SPACE_12, SPACE_16, TILE};
use egui::epaint::text::Galley;
use egui::{Color32, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, accesskit};
use std::sync::Arc;

/// Side of a swatch in logical points.
pub const SWATCH_SIZE: f32 = 20.0;

/// One cell of a [`choice_grid`].
#[derive(Debug, Clone, Copy)]
pub struct ChoiceCell<'a> {
    /// Stable id of the cell.
    pub id: &'a str,
    /// Visible text (an emoji, a choice name) and accessible name.
    pub label: &'a str,
    /// Shown selected.
    pub selected: bool,
    /// Can be picked.
    pub enabled: bool,
}

/// A grid of labelled buttons, `columns` per row; returns the index of the picked cell.
pub fn choice_grid(ui: &mut Ui, theme: &Theme, cells: &[ChoiceCell<'_>], columns: usize) -> Option<usize> {
    let mut picked = None;
    // Rows of `columns` cells; a zero column count is one cell per row
    for (row, chunk) in cells.chunks(columns.max(1)).enumerate() {
        ui.horizontal(|ui| {
            // Each cell is a ghost button, pressed when selected
            for (column, cell) in chunk.iter().enumerate() {
                let response = button_min_width(
                    ui,
                    theme,
                    cell.id,
                    cell.label,
                    ButtonVariant::Picker,
                    cell.selected,
                    cell.enabled,
                    0.0,
                );
                // The first click of the frame wins
                if response.clicked() && picked.is_none() {
                    picked = Some(row * columns.max(1) + column);
                }
            }
        });
    }
    picked
}

/// One card of [`option_cards`] (the design's `<button class="card">` with a tile, a medium title and a small muted line).
#[derive(Debug, Clone, Copy)]
pub struct OptionCard<'a> {
    /// Stable id of the card.
    pub id: &'a str,
    /// The glyph on the tile.
    pub icon: Icon,
    /// The medium title.
    pub title: &'a str,
    /// The small muted explanation.
    pub detail: &'a str,
    /// Draws the border in the accent (`--sx-accent-border`): the option that is the default.
    pub emphasised: bool,
}

/// The padding of a card (`.card { padding: 16px }`) with its 1 px border, which CSS counts outside the padding.
const OPTION_PAD: f32 = SPACE_16 + 1.0;
/// The gap between the rows inside a card (`.card { gap: 12px }`).
const OPTION_GAP: f32 = SPACE_12;
/// The gap between the cells of a grid (`.grid { gap: 8px }`).
const OPTION_GRID_GAP: f32 = SPACE_8;
/// The side of the tile (`--sx-tile`) and of the glyph on it (`.tile .ic`).
const OPTION_TILE: f32 = TILE;
/// The glyph on the tile.
const OPTION_GLYPH: f32 = 22.0;

/// The laid-out texts of one card: the title and the detail wrapped to the card's inner width.
fn layout_option_texts(
    ui: &Ui,
    theme: &Theme,
    card: &OptionCard<'_>,
    inner: f32,
) -> (Arc<Galley>, Arc<Galley>) {
    let p = theme.palette();
    let title = layout_centred(
        ui,
        card.title,
        (crate::fonts::font(13.0, 500), p.text),
        (inner, OPTION_TITLE_LINE),
    );
    let detail = layout_centred(
        ui,
        card.detail,
        (crate::fonts::font(12.0, 400), p.text_secondary),
        (inner, OPTION_DETAIL_LINE),
    );
    (title, detail)
}

/// The line height of a card's title (`body`: 13 / 18) and of its detail (`.small`: 12 / 16).
const OPTION_TITLE_LINE: f32 = 18.0;
/// The line height of a card's detail.
const OPTION_DETAIL_LINE: f32 = 16.0;

/// Lays out `text` wrapped to `width` with every line centred (`text-align: center`); its x origin is the column's middle.
fn layout_centred(
    ui: &Ui,
    text: &str,
    (font, color): (egui::FontId, egui::Color32),
    (width, line): (f32, f32),
) -> Arc<Galley> {
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), font, color, width);
    job.halign = egui::Align::Center;
    // One section holds the whole text
    job.sections
        .iter_mut()
        .for_each(|s| s.format.line_height = Some(line));
    ui.painter().layout_job(job)
}

/// Paints one card: the surface, the tile with its glyph, then the two centred texts.
fn paint_option_card(
    ui: &Ui,
    theme: &Theme,
    (rect, response): (Rect, &Response),
    (card, title, detail): (&OptionCard<'_>, Arc<Galley>, Arc<Galley>),
) {
    let p = theme.palette();
    // The border is the accent one for the default option
    let border = if card.emphasised {
        theme.accent.border
    } else {
        p.border
    };
    ui.painter().rect(
        rect,
        RADIUS_MD,
        p.bg_card,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    // The tile is centred at the top, inside the padding
    let tile = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.top() + OPTION_PAD + OPTION_TILE / 2.0),
        Vec2::splat(OPTION_TILE),
    );
    ui.painter().rect_filled(tile, RADIUS_MD, theme.accent.subtle);
    card.icon.image(OPTION_GLYPH).tint(theme.accent.start).paint_at(
        ui,
        Rect::from_center_size(tile.center(), Vec2::splat(OPTION_GLYPH)),
    );
    // The title, then the detail, each centred in the card
    let title_top = tile.bottom() + OPTION_GAP;
    let detail_top = title_top + title.size().y + OPTION_GAP;
    // A centred galley is placed by its middle line
    let title_at = Pos2::new(rect.center().x, title_top);
    let detail_at = Pos2::new(rect.center().x, detail_top);
    ui.painter().galley(title_at, title, p.text);
    ui.painter().galley(detail_at, detail, p.text_secondary);
    // The focus ring is drawn outside the border, only while the card has the focus
    let look = look::get_button_look(
        theme,
        ButtonVariant::Ghost,
        false,
        look::get_interaction(response, true),
    );
    ui.painter()
        .rect_stroke(rect.expand(2.0), RADIUS_MD, look.focus, StrokeKind::Outside);
}

/// A grid of cards, `columns` per row, as wide as the room (`.grid.cols3` of `<button class="card">`): the cells of a row are
/// equally high; returns the index of the pressed card.
pub fn option_cards(ui: &mut Ui, theme: &Theme, cards: &[OptionCard<'_>], columns: usize) -> Option<usize> {
    let columns = columns.max(1);
    let width = ui.available_width();
    // The columns share the width less the gaps between them
    let cell = (width - OPTION_GRID_GAP * (columns - 1) as f32) / columns as f32;
    let inner = (cell - 2.0 * OPTION_PAD).max(1.0);
    let mut picked = None;
    // One row of cards per chunk of `columns`
    for (row, chunk) in cards.chunks(columns).enumerate() {
        let texts: Vec<_> = chunk
            .iter()
            .map(|c| layout_option_texts(ui, theme, c, inner))
            .collect();
        // The tallest cell of the row sets the height of every cell
        let content = texts
            .iter()
            .map(|(title, detail)| OPTION_TILE + OPTION_GAP + title.size().y + OPTION_GAP + detail.size().y)
            .fold(0.0_f32, f32::max);
        let (strip, _) = ui.allocate_exact_size(Vec2::new(width, content + 2.0 * OPTION_PAD), Sense::hover());
        // One interactive card per cell of the row
        for (column, (card, (title, detail))) in chunk.iter().zip(texts).enumerate() {
            let rect = Rect::from_min_size(
                strip.min + Vec2::new(column as f32 * (cell + OPTION_GRID_GAP), 0.0),
                Vec2::new(cell, strip.height()),
            );
            let response = ui.interact(rect, ui.scope_id().with(card.id), Sense::click());
            let label = format!("{} — {}", card.title, card.detail);
            response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Button, true, &label));
            a11y::annotate(ui.ctx(), &response, card.id);
            paint_option_card(ui, theme, (rect, &response), (card, title, detail));
            // The first press of the frame wins
            if response.clicked() && picked.is_none() {
                picked = Some(row * columns + column);
            }
        }
    }
    picked
}

/// One swatch of a [`swatch_row`].
#[derive(Debug, Clone, Copy)]
pub struct Swatch<'a> {
    /// Stable id.
    pub id: &'a str,
    /// Accessible name (the colour's hex).
    pub label: &'a str,
    /// The colour painted.
    pub color: Color32,
    /// Shown selected (ring).
    pub selected: bool,
}

/// A row of square colour swatches; returns the picked index.
pub fn swatch_row(ui: &mut Ui, theme: &Theme, swatches: &[Swatch<'_>]) -> Option<usize> {
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        // One square per colour
        for (index, swatch) in swatches.iter().enumerate() {
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(SWATCH_SIZE), Sense::click());
            response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Button, true, swatch.label));
            a11y::annotate(ui.ctx(), &response, swatch.id);
            paint_swatch(ui, theme, rect, swatch);
            // The first click of the frame wins
            if response.clicked() && picked.is_none() {
                picked = Some(index);
            }
        }
    });
    picked
}

/// Space between the cells of a [`swatch_grid`] (`.chk-grid { gap: 4px }`).
const GRID_GAP: f32 = 4.0;
/// Corner radius of a cell of a [`swatch_grid`] (`.sw-cell { border-radius: 5px }`).
const CELL_RADIUS: u8 = 5;

/// A grid of square colour cells `columns` across the whole width (`.chk-grid` of `.sw-cell`); returns the picked index.
pub fn swatch_grid(ui: &mut Ui, theme: &Theme, swatches: &[Swatch<'_>], columns: usize) -> Option<usize> {
    let p = theme.palette();
    // The cells share what the gaps leave of the width
    let side = (ui.available_width() - GRID_GAP * columns.saturating_sub(1) as f32) / columns.max(1) as f32;
    let mut picked = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(GRID_GAP);
        // One line per `columns` swatches
        for (line, cells) in swatches.chunks(columns.max(1)).enumerate() {
            ui.horizontal(|ui| {
                // One square per colour of the line
                for (place, swatch) in cells.iter().enumerate() {
                    let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
                    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Button, true, swatch.label));
                    a11y::annotate(ui.ctx(), &response, swatch.id);
                    ui.painter().rect(
                        rect,
                        CELL_RADIUS,
                        swatch.color,
                        Stroke::new(1.0, p.border_strong),
                        StrokeKind::Inside,
                    );
                    // The first click of the frame wins
                    if response.clicked() && picked.is_none() {
                        picked = Some(line * columns + place);
                    }
                }
            });
        }
    });
    picked
}

/// Paints one swatch: its colour, a border, and a ring when selected.
fn paint_swatch(ui: &Ui, theme: &Theme, rect: Rect, swatch: &Swatch<'_>) {
    let p = theme.palette();
    ui.painter().rect_filled(rect, look::get_radius(), swatch.color);
    ui.painter().rect_stroke(
        rect,
        look::get_radius(),
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    ui.painter().rect_stroke(
        rect.expand(2.0),
        look::get_radius(),
        get_ring(theme, swatch.selected),
        StrokeKind::Outside,
    );
}

/// The selection ring: accent when selected, invisible otherwise.
fn get_ring(theme: &Theme, selected: bool) -> Stroke {
    // Selected swatches carry the accent ring
    if selected {
        Stroke::new(2.0, theme.palette().text)
    } else {
        Stroke::NONE
    }
}

/// What the colour panel shows.
pub struct ColorPanelSpec<'a> {
    /// Stable id prefix (`opt-border-color-panel`); inner ids are `<id>-hex` and `<id>-opacity`.
    pub id: &'a str,
    /// Accessible name of the hex box.
    pub hex_label: &'a str,
    /// Accessible name of the opacity slider.
    pub opacity_label: &'a str,
    /// The palette swatches.
    pub swatches: &'a [Swatch<'a>],
    /// The recently used colours.
    pub recent: &'a [Swatch<'a>],
}

/// What the colour panel reports this frame.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ColorPanelOut {
    /// A palette swatch was picked.
    pub picked: Option<usize>,
    /// A recent swatch was picked.
    pub picked_recent: Option<usize>,
    /// The hex text was edited.
    pub hex_edited: bool,
    /// The opacity moved.
    pub opacity_changed: bool,
}

/// The colour panel: palette, recent colours, hex box and opacity percent (0–100).
pub fn color_panel(
    ui: &mut Ui,
    theme: &Theme,
    spec: &ColorPanelSpec<'_>,
    hex: &mut String,
    opacity: &mut f64,
) -> ColorPanelOut {
    // Steps of `color_panel`, in order
    let mut out = ColorPanelOut {
        picked: swatch_row(ui, theme, spec.swatches),
        ..ColorPanelOut::default()
    };
    out.picked_recent = swatch_row(ui, theme, spec.recent);
    let hex_id = format!("{}-hex", spec.id);
    let text = TextFieldSpec {
        id: &hex_id,
        label: spec.hex_label,
        hint: "#RRGGBB",
        kind: TextKind::Single,
        invalid: false,
        enabled: true,
        width: 120.0,
    };
    let edit: Response = text_field(ui, theme, &text, hex);
    out.hex_edited = edit.changed();
    let opacity_id = format!("{}-opacity", spec.id);
    let range = SliderSpec {
        id: &opacity_id,
        label: spec.opacity_label,
        min: 0.0,
        max: 100.0,
        step: 1.0,
        suffix: "%",
        show_value: true,
        enabled: true,
        width: 200.0,
    };
    out.opacity_changed = slider(ui, theme, &range, opacity).changed();
    out
}

/// A menu that opens when `target` is clicked (the editor's File menu); returns the picked entry index.
pub fn click_menu(target: &Response, theme: &Theme, id: &str, entries: &[MenuEntry<'_>]) -> Option<usize> {
    show_menu(egui::Popup::menu(target), target, theme, id, entries)
}

/// The width of a [`small_menu`]: room for a name and its keys (the design asks for 200 at least).
const SMALL_MENU: f32 = 240.0;

/// The menu of [`click_menu`] with the width of a menu instead of that of a panel.
pub fn small_menu(target: &Response, theme: &Theme, id: &str, entries: &[MenuEntry<'_>]) -> Option<usize> {
    let popup = egui::Popup::menu(target).width(SMALL_MENU);
    show_menu(popup, target, theme, id, entries)
}

/// Shows `popup` with the entries; returns the picked one.
fn show_menu(
    popup: egui::Popup<'_>,
    target: &Response,
    theme: &Theme,
    id: &str,
    entries: &[MenuEntry<'_>],
) -> Option<usize> {
    let shown = popup.show(|ui| menu_list(ui, theme, id, entries));
    let picked = shown.and_then(|r| r.inner);
    // A pick closes the menu
    if picked.is_some() {
        egui::Popup::close_id(&target.ctx, egui::Popup::default_response_id(target));
    }
    picked
}

/// The line a line-style picker shows before its chevron.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineSample {
    /// An unbroken line.
    Solid,
    /// Dashes.
    Dashed,
    /// Dots.
    Dotted,
}

/// What a toolbar picker shows before its text.
#[derive(Debug, Clone, Copy)]
pub enum PickerLead<'a> {
    /// Nothing.
    None,
    /// A 22 px swatch of the colour over the checkerboard.
    Swatch(Color32),
    /// The 6 px dot of the thickness.
    Dot,
    /// A 22 px line in the chosen style.
    Line(LineSample),
    /// A 14 px glyph by name.
    Icon(&'a str),
}

/// The height of a picker in a toolbar (`.opt-bar .picker { height: 32px }`).
const PICKER_H: f32 = 32.0;
/// Padding and border at the left and right (`.picker { padding: 0 8px 0 6px }`).
const PICKER_SIDES: (f32, f32) = (7.0, 9.0);
/// The gap between the parts (`.picker { gap: 8px }`).
const PICKER_PART_GAP: f32 = 8.0;
/// The chevron of a colour picker (`.picker > .ic:last-child { font-size: 12px }`), and of a choice picker, whose native
/// select follows it in the old markup so the rule does not apply.
const PICKER_CARET: (f32, f32) = (12.0, 16.0);
/// The height of a picker outside a toolbar (`.picker { height: var(--sx-h-md) }`).
const PICKER_FRAMED_H: f32 = 34.0;
/// The side of the swatch.
const PICKER_SWATCH: f32 = 22.0;

/// The width a lead takes.
fn get_lead_width(lead: PickerLead<'_>) -> f32 {
    // The sizes of `.swatch`, `.dot`, `.line` and a 14 px `.ic`
    match lead {
        PickerLead::None => 0.0,
        PickerLead::Swatch(_) => PICKER_SWATCH,
        PickerLead::Dot => 6.0,
        PickerLead::Line(_) => 22.0,
        PickerLead::Icon(_) => 14.0,
    }
}

/// The dash and gap of a line sample; a solid line has no gap.
fn get_dashes(sample: LineSample) -> Option<(f32, f32)> {
    // A dotted line is 2 px dots 2 px apart, a dashed one 6 px dashes 4 px apart
    match sample {
        LineSample::Solid => None,
        LineSample::Dashed => Some((6.0, 4.0)),
        LineSample::Dotted => Some((2.0, 2.0)),
    }
}

/// The 2 px line of a line-style picker.
fn paint_line(ui: &Ui, rect: Rect, sample: LineSample, ink: Color32) {
    let y = rect.center().y;
    let stroke = Stroke::new(2.0, ink);
    let points = [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)];
    // Dashes are cut out of the line, a solid one is drawn whole
    match get_dashes(sample) {
        Some((dash, gap)) => {
            ui.painter()
                .extend(egui::Shape::dashed_line(&points, stroke, dash, gap));
        }
        None => {
            ui.painter().line_segment(points, stroke);
        }
    }
}

/// The swatch: the checkerboard, the colour over it, a 1 px edge.
fn paint_picker_swatch(ui: &Ui, theme: &Theme, rect: Rect, color: Color32) {
    let palette = theme.palette();
    // The checker shows through a see-through colour
    for (cell, second) in super::canvas::checker_cells(rect.shrink(1.0)) {
        let cell_color = [palette.checker_a, palette.checker_b][usize::from(second)];
        ui.painter().rect_filled(cell, 0.0, cell_color);
    }
    ui.painter().rect(
        rect,
        5.0,
        color,
        Stroke::new(1.0, palette.control_border_hover),
        StrokeKind::Inside,
    );
}

/// Paints the lead at `left`, centred on the row.
fn paint_lead(ui: &Ui, theme: &Theme, rect: Rect, lead: PickerLead<'_>) {
    let ink = theme.palette().text;
    let width = get_lead_width(lead);
    let area = Rect::from_min_size(
        Pos2::new(rect.left() + PICKER_SIDES.0, rect.center().y - width / 2.0),
        Vec2::splat(width),
    );
    // One drawing per kind of lead
    match lead {
        PickerLead::None => {}
        PickerLead::Swatch(color) => paint_picker_swatch(ui, theme, area, color),
        PickerLead::Dot => {
            ui.painter().circle_filled(area.center(), width / 2.0, ink);
        }
        PickerLead::Line(sample) => paint_line(ui, area, sample, ink),
        PickerLead::Icon(name) => paint_named(ui, area, name, ink),
    }
}

/// A named glyph filling `area`; nothing for an unknown name.
fn paint_named(ui: &Ui, area: Rect, name: &str, ink: Color32) {
    // A name neither set has leaves the place empty
    if let Some(image) = crate::icons::named_icon(name, area.width()) {
        image.tint(ink).paint_at(ui, area);
    }
}

/// The background and border: a framed picker has the control's, one in the option bar is clear until hovered.
fn get_picker_surface(theme: &Theme, hovered: bool, framed: bool) -> (Color32, Color32) {
    let palette = theme.palette();
    // `.picker` against `.opt-bar .picker { background: transparent; border-color: transparent }`
    match (framed, hovered) {
        (true, false) => (palette.control_bg, palette.control_border),
        (true, true) => (palette.control_hover, palette.control_border),
        (false, true) => (palette.control_hover, Color32::TRANSPARENT),
        (false, false) => (Color32::TRANSPARENT, Color32::TRANSPARENT),
    }
}

/// The chevron's size and colour: a colour picker's small and faint, a choice picker's as its text.
fn get_picker_caret(theme: &Theme, lead: PickerLead<'_>) -> (f32, Color32) {
    let palette = theme.palette();
    // Only the colour picker ends with the chevron in the old markup
    if matches!(lead, PickerLead::Swatch(_)) {
        (PICKER_CARET.0, palette.text_tertiary)
    } else {
        (PICKER_CARET.1, palette.text)
    }
}

/// The face of a `.picker` in the option bar: the lead, the chosen text and a chevron, 32 px high, clear until hovered. The
/// caller opens its list or panel on a click. `label` is the accessible name, `text` the accessible value.
pub fn picker_button(
    ui: &mut Ui,
    theme: &Theme,
    (id, label): (&str, &str),
    lead: PickerLead<'_>,
    text: Option<&str>,
) -> Response {
    render_picker_face(ui, theme, (id, label), (lead, text), false)
}

/// A [`picker_button`] with its own frame, 34 px high (`.picker` outside the option bar: the editor's zoom).
pub fn framed_picker_button(
    ui: &mut Ui,
    theme: &Theme,
    (id, label): (&str, &str),
    lead: PickerLead<'_>,
    text: Option<&str>,
) -> Response {
    render_picker_face(ui, theme, (id, label), (lead, text), true)
}

/// The height of a picker: a control's when framed.
fn get_picker_height(framed: bool) -> f32 {
    // `.opt-bar .picker { height: 32px }`
    if framed { PICKER_FRAMED_H } else { PICKER_H }
}

/// The lead, the text and the chevron in their surface.
fn render_picker_face(
    ui: &mut Ui,
    theme: &Theme,
    (id, label): (&str, &str),
    (lead, text): (PickerLead<'_>, Option<&str>),
    framed: bool,
) -> Response {
    let ink = theme.palette().text;
    let galley = text.map(|text| {
        ui.painter()
            .layout_no_wrap(text.to_owned(), crate::fonts::font(13.0, 400), ink)
    });
    let (caret, caret_ink) = get_picker_caret(theme, lead);
    // The lead, the text and the chevron, each a gap after the one before
    let widths = [
        get_lead_width(lead),
        galley.as_ref().map_or(0.0, |g| g.size().x),
        caret,
    ];
    let parts: Vec<f32> = widths.into_iter().filter(|w| *w > 0.0).collect();
    let gaps = PICKER_PART_GAP * (parts.len() - 1) as f32;
    let width = PICKER_SIDES.0 + parts.iter().sum::<f32>() + gaps + PICKER_SIDES.1;
    let size = Vec2::new(width, get_picker_height(framed));
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let value = text.unwrap_or_default();
    response.widget_info(|| {
        let mut info = WidgetInfo::labeled(accesskit::Role::Button, true, label);
        info.current_text_value = Some(value.to_owned());
        info
    });
    let (fill, border) = get_picker_surface(theme, response.hovered(), framed);
    ui.painter().rect(
        rect,
        look::get_radius(),
        fill,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    paint_lead(ui, theme, rect, lead);
    let chevron = Rect::from_center_size(
        Pos2::new(rect.right() - PICKER_SIDES.1 - caret / 2.0, rect.center().y),
        Vec2::splat(caret),
    );
    Icon::ChevronDown
        .image(caret)
        .tint(caret_ink)
        .paint_at(ui, chevron);
    render_picker_text(ui, galley, (chevron.left(), rect.center().y), ink);
    // The focus ring around the box, then the stable id
    ui.painter().rect_stroke(
        rect.expand(2.0),
        look::get_radius(),
        look::get_focus_stroke(theme, response.has_focus()),
        StrokeKind::Outside,
    );
    a11y::annotate(ui.ctx(), &response, id);
    response
}

/// The text of a picker, if it has one: it ends a gap before the chevron's left edge, centred on the box's middle line.
fn render_picker_text(
    ui: &Ui,
    galley: Option<std::sync::Arc<egui::Galley>>,
    (chevron_left, middle): (f32, f32),
    ink: Color32,
) {
    // A picker with a lead only has no text
    let Some(galley) = galley else {
        return;
    };
    let at = Pos2::new(
        chevron_left - PICKER_PART_GAP - galley.size().x,
        middle - galley.size().y / 2.0,
    );
    ui.painter().galley(at, galley, ink);
}

/// A square cell that shows a picture from SVG bytes, `side` wide (`.emoji-cell`): clear until hovered, the picture in the
/// middle. It is drawn only while in view, so a long grid loads only what is seen. `label` is its accessible name, `tip` the
/// words shown on hover, `uri` the name the picture is cached under.
pub fn picture_button(
    ui: &mut Ui,
    theme: &Theme,
    (id, label, tip): (&str, &str, &str),
    (uri, svg): (&str, &'static str),
    side: f32,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Button, true, label));
    // A cell scrolled out of view loads nothing
    if ui.is_rect_visible(rect) {
        render_picture_cell(ui, theme, (rect, &response), (uri, svg));
    }
    a11y::annotate(ui.ctx(), &response, id);
    response.on_hover_text(tip)
}

/// The surface, the picture and the focus ring of a [`picture_button`] in view.
fn render_picture_cell(
    ui: &mut Ui,
    theme: &Theme,
    (rect, response): (Rect, &Response),
    (uri, svg): (&str, &'static str),
) {
    let fill = get_picker_surface(theme, response.hovered(), false).0;
    ui.painter().rect_filled(rect, look::get_radius(), fill);
    egui::Image::from_bytes(uri.to_owned(), svg.as_bytes()).paint_at(
        ui,
        Rect::from_center_size(rect.center(), Vec2::splat(PICTURE_SIDE)),
    );
    ui.painter().rect_stroke(
        rect,
        look::get_radius(),
        look::get_focus_stroke(theme, response.has_focus()),
        StrokeKind::Inside,
    );
}

/// The side of the picture inside a [`picture_button`] (the old 20 px emoji glyph with the SVG's own surround).
const PICTURE_SIDE: f32 = 22.0;
