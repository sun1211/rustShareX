//! Widgets of App. B §2 (Button, toggles, fields, collections, dialogs, surfaces, hover hints). Each reads its colours
//! from a pure look function and publishes a stable AccessKit id (convention §8: no decisions in the drawing code).

#[cfg(test)]
mod canvas_tests;
#[cfg(test)]
mod kit_tests;
pub mod logic;
#[cfg(test)]
mod logic_tests;
pub mod look;
#[cfg(test)]
mod pickers_tests;
#[cfg(test)]
mod ported_tests;
#[cfg(test)]
mod tests;

use crate::a11y;
use crate::theme::Theme;
use crate::theme::generated::{H_MD, RADIUS_PILL, SPACE_8, SPACE_12};
use egui::{
    Color32, FontId, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, accesskit,
};
pub use look::{ButtonVariant, Interaction};

mod canvas;
mod card_action;
mod collections;
mod dialog;
mod fields;
mod input;
mod pickers;
mod surfaces;
mod toolbar_dialog;

pub use canvas::{CHECKER_CELL, ImageCanvasOut, ImageCanvasSpec, image_canvas};
pub use card_action::{CardActionSpec, card_action};
pub use collections::{
    ListBoxOut, ListItem, MenuEntry, MenuItem, MenuKind, SettingsNavSpec, TabSpec, ToolbarItem, context_menu,
    list_box, list_box_opening, menu_list, settings_navigation, tabs, toolbar, tree, virtual_list,
};
pub use dialog::{
    DialogButton, DialogOutcome, DialogSpec, MessageDialogSpec, MessageKind, dialog, message_dialog,
    window_frame,
};
pub use fields::{
    AutoCompleteSpec, ColorInputSpec, NumberFieldSpec, SelectOption, SelectSpec, SliderSpec, TextAreaSpec,
    TextFieldSpec, TextKind, autocomplete, color_input, number_field, select, slider, text_area, text_field,
};
pub use logic::TreeNode;
pub use pickers::{
    ChoiceCell, ColorPanelOut, ColorPanelSpec, SWATCH_SIZE, Swatch, choice_grid, click_menu, color_panel,
    swatch_row,
};
pub use surfaces::{
    IconButtonSpec, RadioOption, StatusKind, capsule, card, empty_block, floating_bar, heading_block,
    icon_button, icon_button_sized, icon_tile, kbd, labeled_switch_row, logo_badge, panel_head, radio,
    radio_group, rule, separator, status_bar, status_icon, tile,
};
pub use toolbar_dialog::{
    ToolbarDialogAction, ToolbarDialogSpec, ToolbarLabels, ToolbarRow, code_of, toolbar_dialog,
};

/// Checkbox or switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToggleKind {
    /// Square box with a check.
    Checkbox,
    /// Pill track with a knob.
    Switch,
}

/// Font of control labels.
fn get_label_font() -> FontId {
    FontId::proportional(13.0)
}

/// Accessibility role of a toggle kind.
fn get_toggle_role(kind: ToggleKind) -> accesskit::Role {
    // Switch has its own role; a checkbox keeps egui's
    match kind {
        ToggleKind::Switch => accesskit::Role::Switch,
        ToggleKind::Checkbox => accesskit::Role::CheckBox,
    }
}

/// Size of the toggle's box or track.
fn get_toggle_size(kind: ToggleKind) -> Vec2 {
    // The switch track is a wide pill
    match kind {
        ToggleKind::Switch => Vec2::new(32.0, 18.0),
        ToggleKind::Checkbox => Vec2::splat(16.0),
    }
}

/// Corner radius of the toggle's box or track.
fn get_toggle_radius(kind: ToggleKind) -> f32 {
    // Pill for switches, small radius for checkboxes
    match kind {
        ToggleKind::Switch => RADIUS_PILL,
        ToggleKind::Checkbox => 4.0,
    }
}

/// Where the knob or check sits inside the track, as (centre, radius); the checkbox mark is a dot at the centre.
fn get_knob(rect: Rect, kind: ToggleKind, on: bool) -> (Pos2, f32) {
    let r = rect.height() / 2.0 - 3.0;
    // Knob slides to the right when on
    let x = if on {
        rect.right() - r - 3.0
    } else {
        rect.left() + r + 3.0
    };
    // Checkbox mark stays centred
    let centre = match kind {
        ToggleKind::Switch => Pos2::new(x, rect.center().y),
        ToggleKind::Checkbox => rect.center(),
    };
    (centre, r)
}

/// Whether the knob or mark is visible: always on a switch, only when checked on a checkbox.
fn get_mark_alpha(kind: ToggleKind, on: bool) -> f32 {
    // Unchecked boxes show no mark
    match (kind, on) {
        (ToggleKind::Checkbox, false) => 0.0,
        (ToggleKind::Checkbox, true) | (ToggleKind::Switch, _) => 1.0,
    }
}

/// Draws a button and returns its response. `id` is the stable `s-…` AccessKit id.
pub fn button(
    ui: &mut Ui,
    theme: &Theme,
    id: &str,
    label: &str,
    variant: ButtonVariant,
    active: bool,
    enabled: bool,
) -> Response {
    // A plain button hugs its text
    button_min_width(ui, theme, id, label, variant, active, enabled, 0.0)
}

/// The width a plain button labelled `label` has, for laying out equal-width columns.
pub fn measure_button_width(ui: &Ui, label: &str) -> f32 {
    // The same measuring as the button itself
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), get_label_font(), Color32::PLACEHOLDER);
    get_button_width(galley.size().x, 0.0)
}

/// The width a button needs: its text plus the padding, but never less than `min_width`.
pub fn get_button_width(text_width: f32, min_width: f32) -> f32 {
    (text_width + 2.0 * SPACE_12).max(min_width)
}

/// Like [`button`], but at least `min_width` wide (equal-width columns, full-width option lists); the label stays
/// left-aligned as in a plain button.
#[allow(clippy::too_many_arguments)]
pub fn button_min_width(
    ui: &mut Ui,
    theme: &Theme,
    id: &str,
    label: &str,
    variant: ButtonVariant,
    active: bool,
    enabled: bool,
    min_width: f32,
) -> Response {
    // Measure the label first so the button hugs its text
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), get_label_font(), Color32::PLACEHOLDER);
    let size = Vec2::new(get_button_width(galley.size().x, min_width), H_MD);
    let (rect, response) = ui.allocate_exact_size(size, look::get_sense(enabled));
    // Accessible name and enabled state
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Button, enabled, label));
    let look = look::get_button_look(theme, variant, active, look::get_interaction(&response, enabled));
    // Paint background, label and focus ring, then publish the stable id
    let painter = ui.painter();
    painter.rect(
        rect,
        look::get_radius(),
        look.fill,
        Stroke::new(1.0, look.border),
        StrokeKind::Inside,
    );
    painter.galley(
        Pos2::new(rect.left() + SPACE_12, rect.center().y - galley.size().y / 2.0),
        galley,
        look.text,
    );
    painter.rect_stroke(
        rect.expand(2.0),
        look::get_radius(),
        look.focus,
        StrokeKind::Outside,
    );
    a11y::annotate(ui.ctx(), &response, id);
    response
}

/// Paints the box or track of a toggle with its knob or mark.
pub(crate) fn paint_track(
    painter: &egui::Painter,
    track: Rect,
    kind: ToggleKind,
    on: bool,
    look: &look::ToggleLook,
) {
    // Box or pill first
    painter.rect(
        track,
        get_toggle_radius(kind),
        look.fill,
        Stroke::new(1.0, look.border),
        StrokeKind::Inside,
    );
    // Then the sliding knob or the check dot
    let (centre, radius) = get_knob(track, kind, on);
    painter.circle_filled(centre, radius, look.mark.gamma_multiply(get_mark_alpha(kind, on)));
}

/// Draws a checkbox or switch with its label; `on` flips on click.
pub fn toggle(
    ui: &mut Ui,
    theme: &Theme,
    id: &str,
    label: &str,
    on: &mut bool,
    kind: ToggleKind,
    enabled: bool,
) -> Response {
    // Measure label and box so the row is box + gap + text
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), get_label_font(), Color32::PLACEHOLDER);
    let box_size = get_toggle_size(kind);
    let size = Vec2::new(box_size.x + SPACE_8 + galley.size().x, H_MD);
    let (rect, mut response) = ui.allocate_exact_size(size, look::get_sense(enabled));
    // A click flips the value (disabled controls get no clicks)
    let before = *on;
    *on = look::get_toggled(*on, response.clicked());
    // Callers read `changed()` for a flip, so report it
    if *on != before {
        response.mark_changed();
    }
    let value = *on;
    // Accessible name and checked state
    response.widget_info(|| WidgetInfo::selected(accesskit::Role::CheckBox, enabled, value, label));
    let look = look::get_toggle_look(theme, value, look::get_interaction(&response, enabled));
    // Box or track vertically centred in the row
    let track = Rect::from_min_size(
        Pos2::new(rect.left(), rect.center().y - box_size.y / 2.0),
        box_size,
    );
    // Paint track, knob, label and focus ring, then publish id and role
    let painter = ui.painter();
    paint_track(painter, track, kind, value, &look);
    painter.galley(
        Pos2::new(track.right() + SPACE_8, rect.center().y - galley.size().y / 2.0),
        galley,
        look.text,
    );
    painter.rect_stroke(
        track.expand(2.0),
        get_toggle_radius(kind),
        look.focus,
        StrokeKind::Outside,
    );
    a11y::annotate(ui.ctx(), &response, id);
    a11y::set_role(ui.ctx(), &response, get_toggle_role(kind));
    response
}

/// Value published for a progress bar in percent; `None` stays indeterminate.
fn get_percent(fraction: Option<f32>) -> Option<f64> {
    fraction.map(|f| f64::from(look::get_progress_fraction(f)) * 100.0)
}

/// The filled span (start, end) as fractions of the track.
fn get_fill_span(fraction: Option<f32>, time: f64) -> (f32, f32) {
    // Determinate bars fill from the left; indeterminate ones sweep
    match fraction {
        Some(f) => (0.0, look::get_progress_fraction(f)),
        None => look::get_indeterminate_span(time),
    }
}

/// Draws a 6px progress bar of `width` points; `None` is the indeterminate sweep.
pub fn progress_bar(ui: &mut Ui, theme: &Theme, id: &str, fraction: Option<f32>, width: f32) -> Response {
    // Track and the filled span (determinate share or the sweeping segment)
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 6.0), Sense::hover());
    let (from, to) = get_fill_span(fraction, ui.input(|i| i.time));
    let fill = Rect::from_min_max(
        Pos2::new(rect.left() + rect.width() * from, rect.top()),
        Pos2::new(rect.left() + rect.width() * to, rect.bottom()),
    );
    // Paint the track then the fill, and publish the progress semantics
    let painter = ui.painter();
    painter.rect_filled(rect, RADIUS_PILL, theme.palette().bg_inset);
    painter.rect_filled(fill, RADIUS_PILL, theme.accent.start);
    a11y::annotate(ui.ctx(), &response, id);
    a11y::set_role(ui.ctx(), &response, accesskit::Role::ProgressIndicator);
    a11y::set_range(ui.ctx(), &response, 0.0, 100.0, get_percent(fraction));
    ui.request_repaint_after_secs(get_repaint_delay(fraction));
    response
}

/// Seconds until the next repaint: animate the indeterminate sweep, idle otherwise.
fn get_repaint_delay(fraction: Option<f32>) -> f32 {
    // Determinate bars only change when the value does
    match fraction {
        Some(_) => 1.0,
        None => 1.0 / 60.0,
    }
}
