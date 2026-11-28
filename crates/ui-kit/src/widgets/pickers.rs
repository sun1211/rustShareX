//! Pickers of the editor: a grid of labelled cells (choices, emoji), a row of colour swatches and the colour panel that
//! combines swatches, recent colours, a hex box and an opacity slider. Colours and states come from the caller
//! (convention §8: no decisions in the drawing code).

use super::look::{self, ButtonVariant};
use super::{
    MenuEntry, SliderSpec, TextFieldSpec, TextKind, button_min_width, menu_list, slider, text_field,
};
use crate::a11y;
use crate::theme::Theme;
use egui::{Color32, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, accesskit};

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
