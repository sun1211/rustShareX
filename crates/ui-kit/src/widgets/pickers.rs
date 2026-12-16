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

/// The padding of a card (`.card { padding: 16px }`).
const OPTION_PAD: f32 = SPACE_16;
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
    let title = ui.painter().layout(
        card.title.to_owned(),
        crate::fonts::font(13.0, 500),
        p.text,
        inner,
    );
    let detail = ui.painter().layout(
        card.detail.to_owned(),
        crate::fonts::font(12.0, 400),
        p.text_secondary,
        inner,
    );
    (title, detail)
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
    let title_at = Pos2::new(rect.center().x - title.size().x / 2.0, title_top);
    let detail_at = Pos2::new(rect.center().x - detail.size().x / 2.0, detail_top);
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
    let shown = egui::Popup::menu(target).show(|ui| menu_list(ui, theme, id, entries));
    let picked = shown.and_then(|r| r.inner);
    // A pick closes the menu
    if picked.is_some() {
        egui::Popup::close_id(&target.ctx, egui::Popup::default_response_id(target));
    }
    picked
}
