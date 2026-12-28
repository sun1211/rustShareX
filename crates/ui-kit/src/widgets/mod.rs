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
use crate::icons::Icon;
use crate::theme::Theme;
use crate::theme::generated::{H_MD, RADIUS_PILL, SPACE_10};
use egui::{
    Color32, FontId, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, accesskit,
};
pub use look::{ButtonVariant, Interaction};

mod buttons;
mod canvas;
mod card_action;
mod collections;
mod confirm;
mod dialog;
mod dialog_window;
mod fields;
mod grid_list;
mod input;
mod overlay_card;
mod pickers;
mod segmented;
mod status_pill;
mod surfaces;
mod surfaces_cards;
mod tool_frame;
mod toolbar_dialog;

pub use buttons::{
    BigButtonSpec, ButtonSpec, ChoiceSpec, KeysSpec, big_button, button_ex, button_trailing, button_wide,
    choice_button, effect_row, keys_button, measure_button_ex, menu_button,
};
pub use canvas::{CHECKER_CELL, ImageCanvasOut, ImageCanvasSpec, checker_cells, image_canvas};
pub use card_action::{
    CardActionSpec, caption_label, card_action, card_heading, card_heading_action, hint_label,
};
pub use collections::{
    ListBoxOut, ListItem, ListRow, MenuEntry, MenuItem, MenuKind, SettingsNavSpec, TabSpec, ToolbarItem,
    button_tree, context_menu, flush_list_box, flush_mono_list_box, inset_filling_list_box, inset_list_box,
    inset_list_frame, list_box, list_box_opening, list_row_surface, menu_list, settings_navigation, tabs,
    toolbar, tree, virtual_list,
};
pub use confirm::{ConfirmButton, ConfirmSpec, confirm_dialog, footer_buttons};
pub use dialog::{DialogOutcome, DialogSpec, popup_dialog, window_frame};
pub use dialog_window::{
    DialogHead, DialogWindowOutcome, DialogWindowSpec, HeadTile, dialog_head, dialog_window,
};
pub use fields::{
    AutoCompleteSpec, ColorInputSpec, NumberFieldSpec, SelectOption, SelectSpec, SliderSpec, TextAreaSpec,
    TextFieldSpec, TextKind, autocomplete, autocomplete_icon, color_input, color_input_lower,
    color_swatch_input, key_box, mono_box, mono_log_box, number_field, select, slider, slider_row, text_area,
    text_area_filling, text_area_short, text_field, text_field_icon, text_field_mono, value_box,
};
pub use grid_list::{GridListSpec, GridRow, grid_list};
pub use logic::TreeNode;
pub use overlay_card::{OverlayCardSpec, OverlayOutcome, TileTone, overlay_card, overlay_card_plain};
pub use pickers::{
    ChoiceCell, ColorPanelOut, ColorPanelSpec, LineSample, OptionCard, PickerLead, SWATCH_SIZE, Swatch,
    choice_grid, click_menu, color_panel, framed_picker_button, option_cards, picker_button, picture_button,
    small_menu, swatch_grid, swatch_row,
};
pub use segmented::{SegmentSpec, segmented_bar, segmented_choice, segmented_fit, segmented_tabs};
pub use status_pill::{status_pill, status_tile};
pub use surfaces::{
    CapsuleButtonSpec, IconButtonSpec, RadioOption, StatusKind, accent_swatch, capsule_button, capsule_frame,
    capsule_separator, card, card_padded, card_row, classic_scroll_area, classic_scroll_rows, empty_block,
    empty_block_hinted, field, floating_bar, form_row, heading_block, icon_button, icon_button_glyph,
    icon_button_sized, icon_tile, icon_tile_named, kbd, labeled_switch_row, logo_badge, named_toggle,
    page_title, panel_head, radio, radio_group, radio_group_sized, radio_sized, radio_wrapped, rule,
    separator, settings_nav, settings_page, status_icon, switch_row, text_link, tile, visible_scroll_bars,
};
pub use surfaces_cards::{
    badge, badge_accent, badge_outline, badge_success, banner, capsule, capsule_icon, drop_tile, drop_zone,
    drop_zone_filling, kv_grid, measure_badge, menu_card, region_frame, status_bar, status_bar_icon,
    status_bar_with,
};
pub use tool_frame::{Pane, ToolPart, ToolSpec, tool_frame, tool_row};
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

/// Font of plain control labels: `.check`, `.radio`, list and menu rows are `font-weight: 400` at 13 px.
fn get_label_font() -> FontId {
    crate::fonts::font(13.0, 400)
}

/// Font of a button, tab or segment: `.btn { font: 500 13px/1 }`.
fn get_button_font() -> FontId {
    crate::fonts::font(13.0, 500)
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
        ToggleKind::Switch => Vec2::new(34.0, 20.0),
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

/// The height of a toggle's row: a checkbox row is one `.check` line (18 px), a switch row a control high.
fn get_toggle_row_height(kind: ToggleKind) -> f32 {
    // `.check { line-height: 18px }` against a switch that keeps the control height
    match kind {
        ToggleKind::Checkbox => 18.0,
        ToggleKind::Switch => H_MD,
    }
}

/// Where the knob sits inside the track of a switch, as (centre, radius): `.switch::after` is 14 px, at `left: 2px` (16 px
/// when on) inside the 1 px border.
fn get_knob(rect: Rect, on: bool) -> (Pos2, f32) {
    let r = 7.0;
    // Border 1 + left offset 2 (off) or 16 (on) + the radius
    let x = rect.left() + 1.0 + if on { 16.0 } else { 2.0 } + r;
    (Pos2::new(x, rect.center().y), r)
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
        .layout_no_wrap(label.to_owned(), get_button_font(), Color32::PLACEHOLDER);
    get_button_width(galley.size().x, 0.0)
}

/// The width a button needs: its text plus the padding, but never less than `min_width`.
pub fn get_button_width(text_width: f32, min_width: f32) -> f32 {
    // `.btn` has 14 px of padding and a 1 px border on each side
    (text_width + 2.0 * (look::SPACE_14 + look::BUTTON_BORDER)).max(min_width)
}

/// Like [`button`], but at least `min_width` wide (equal-width columns, full-width option lists); the label is centred in it.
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
        .layout_no_wrap(label.to_owned(), get_button_font(), Color32::PLACEHOLDER);
    let size = Vec2::new(get_button_width(galley.size().x, min_width), H_MD);
    let (rect, response) = ui.allocate_exact_size(size, look::get_sense(enabled));
    // Accessible name and enabled state
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Button, enabled, label));
    let look = look::get_button_look(
        theme,
        variant,
        active,
        look::get_button_interaction(&response, enabled),
    );
    // Paint background, label and focus ring, then publish the stable id
    let painter = ui.painter();
    crate::gradient::render_fill(painter, rect, look::get_radius(), look.fill, look.gradient);
    painter.rect_stroke(
        rect,
        look::get_radius(),
        Stroke::new(1.0, look.border),
        StrokeKind::Inside,
    );
    // The label is centred (`.btn { justify-content: center }`); a button that hugs its text has no room to move it
    painter.galley(
        Pos2::new(
            rect.center().x - galley.size().x / 2.0,
            rect.center().y - galley.size().y / 2.0,
        ),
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

/// The tick of a checked box: the lucide check, 12 px, drawn with stroke 3 (`.check .box .ic`).
const TICK_SIZE: f32 = 12.0;
/// Stroke of the tick on the 24 point icon grid.
const TICK_STROKE: f32 = 3.0;

/// Paints the knob of a switch.
fn render_knob(painter: &egui::Painter, track: Rect, on: bool, look: &look::ToggleLook) {
    let (centre, radius) = get_knob(track, on);
    painter.circle_filled(centre, radius, look.mark);
}

/// Paints the tick of a checked box, centred in the box, in the ink that sits on the accent.
fn render_tick(ui: &Ui, track: Rect, look: &look::ToggleLook) {
    let tick = Rect::from_center_size(track.center(), Vec2::splat(TICK_SIZE));
    Icon::Check
        .image_stroked(TICK_SIZE, TICK_STROKE)
        .tint(look.mark)
        .paint_at(ui, tick);
}

/// Paints what a toggle shows inside its box or track: the knob of a switch, the tick of a checked box, nothing in an
/// unchecked box.
fn render_mark(ui: &Ui, track: Rect, kind: ToggleKind, on: bool, look: &look::ToggleLook) {
    // One drawing call per case
    match (kind, on) {
        (ToggleKind::Switch, _) => render_knob(ui.painter(), track, on, look),
        (ToggleKind::Checkbox, true) => render_tick(ui, track, look),
        (ToggleKind::Checkbox, false) => {}
    }
}

/// Paints the box or track of a toggle with its knob or mark.
pub(crate) fn paint_track(ui: &Ui, track: Rect, kind: ToggleKind, on: bool, look: &look::ToggleLook) {
    // Box or pill first: the gradient or flat fill, then the border
    crate::gradient::render_fill(
        ui.painter(),
        track,
        get_toggle_radius(kind),
        look.fill,
        look.gradient,
    );
    ui.painter().rect_stroke(
        track,
        get_toggle_radius(kind),
        Stroke::new(look.border_width, look.border),
        StrokeKind::Inside,
    );
    // Then the sliding knob or the tick
    render_mark(ui, track, kind, on, look);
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
    toggle_with_text(ui, theme, (id, label), (on, kind), (enabled, true))
}

/// A switch or checkbox whose label is only its accessible name, not drawn (`$TS Switch` in a row that names it already).
pub fn toggle_unlabelled(
    ui: &mut Ui,
    theme: &Theme,
    (id, label): (&str, &str),
    (on, kind): (&mut bool, ToggleKind),
    enabled: bool,
) -> Response {
    toggle_with_text(ui, theme, (id, label), (on, kind), (enabled, false))
}

/// The least room a toggle's label is wrapped to.
const LABEL_MIN_WRAP: f32 = 40.0;
/// The line height of a wrapped checkbox label (`.check { line-height: 18px }`).
const CHECK_LINE: f32 = 18.0;

/// The label of a toggle on one line while it fits `room`, else wrapped in it on 18 px lines.
fn layout_toggle_label(ui: &Ui, label: &str, room: f32) -> std::sync::Arc<egui::Galley> {
    let painter = ui.painter();
    let single = painter.layout_no_wrap(label.to_owned(), get_label_font(), Color32::PLACEHOLDER);
    // A label that fits stays as it is laid out
    if single.size().x <= room {
        return single;
    }
    let mut job = egui::text::LayoutJob::simple(
        label.to_owned(),
        get_label_font(),
        Color32::PLACEHOLDER,
        room.max(LABEL_MIN_WRAP),
    );
    // One section holds the whole label
    job.sections
        .iter_mut()
        .for_each(|s| s.format.line_height = Some(CHECK_LINE));
    painter.layout_job(job)
}

/// Where the box sits: on the row's middle, or on the first line of a wrapped checkbox label.
fn get_toggle_middle(rect: Rect, kind: ToggleKind, text_height: f32) -> f32 {
    // Only a checkbox whose label took more than one line moves its box up
    if matches!(kind, ToggleKind::Checkbox) && text_height > CHECK_LINE + 1.0 {
        rect.top() + CHECK_LINE / 2.0
    } else {
        rect.center().y
    }
}

/// [`toggle`] and [`toggle_unlabelled`]: `show_label` says whether the label is painted next to the box.
fn toggle_with_text(
    ui: &mut Ui,
    theme: &Theme,
    (id, label): (&str, &str),
    (on, kind): (&mut bool, ToggleKind),
    (enabled, show_label): (bool, bool),
) -> Response {
    // Measure label and box so the row is box + gap + text (the box alone without a drawn label)
    let box_size = get_toggle_size(kind);
    let galley = layout_toggle_label(ui, label, ui.available_width() - box_size.x - SPACE_10);
    // The gap and the text belong to the row only when the label is drawn
    let text_width = if show_label {
        SPACE_10 + galley.size().x
    } else {
        0.0
    };
    // A wrapped label makes the row taller (`.check { align-items: flex-start }`)
    let text_height = if show_label { galley.size().y } else { 0.0 };
    let size = Vec2::new(
        box_size.x + text_width,
        get_toggle_row_height(kind).max(text_height),
    );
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
    let look = look::get_toggle_look(theme, kind, value, look::get_interaction(&response, enabled));
    // Box or track on the row's middle; beside a wrapped label it sits on the first line
    let middle = get_toggle_middle(rect, kind, text_height);
    let track = Rect::from_min_size(Pos2::new(rect.left(), middle - box_size.y / 2.0), box_size);
    // Paint track, knob, label and focus ring, then publish id and role
    paint_track(ui, track, kind, value, &look);
    let painter = ui.painter();
    // The label is painted only when the row shows it
    show_label.then(|| {
        painter.galley(
            Pos2::new(track.right() + SPACE_10, rect.center().y - galley.size().y / 2.0),
            galley,
            look.text,
        );
    });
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
    painter.rect_filled(rect, RADIUS_PILL, theme.palette().control_pressed);
    crate::gradient::render_fill(
        painter,
        fill,
        RADIUS_PILL,
        theme.accent.start,
        Some((theme.accent.start, theme.accent.end)),
    );
    a11y::annotate(ui.ctx(), &response, id);
    a11y::set_role(ui.ctx(), &response, accesskit::Role::ProgressIndicator);
    a11y::set_range(ui.ctx(), &response, 0.0, 100.0, get_percent(fraction));
    // Only the sweep of an indeterminate bar moves by itself; a determinate bar changes when the value does, and the result that
    // changes it asks for its own frame (plan v6 card R-01, RC3), so it must not keep one coming every second
    if let Some(delay) = get_repaint_delay(fraction) {
        ui.request_repaint_after_secs(delay);
    }
    response
}

/// Paints a skeleton block over `rect`: the grey shape of content that is still loading. It breathes slowly, at 20 frames a second,
/// and only while it is drawn, so a window with everything loaded stays idle.
pub fn skeleton_at(ui: &Ui, theme: &Theme, rect: Rect, corners: impl Into<egui::CornerRadius>) {
    let strength = look::get_skeleton_strength(ui.input(|i| i.time));
    let fill = theme.palette().control_pressed.gamma_multiply(strength);
    ui.painter().rect_filled(rect, corners, fill);
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(50));
}

/// Seconds until the next repaint: the indeterminate sweep animates, a determinate bar asks for nothing.
fn get_repaint_delay(fraction: Option<f32>) -> Option<f32> {
    // Determinate bars only change when the value does
    match fraction {
        Some(_) => None,
        None => Some(1.0 / 60.0),
    }
}
