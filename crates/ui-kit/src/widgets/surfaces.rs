//! Small surfaces and single-purpose controls: IconButton, Radio, Capsule, Separator, LabeledSwitchRow, Tile, Card,
//! PanelHead, StatusBar, StatusIcon, EmptyBlock and Kbd. Colours come from pure look functions; the drawing
//! functions only lay out and paint.

use super::input;
use super::look::{self, ButtonVariant};
use super::{ToggleKind, get_label_font, get_toggle_size, logic, paint_track};
use crate::a11y;
use crate::icons::Icon;
use crate::theme::Theme;
use crate::theme::generated::{
    H_MD, H_SM, ICON_MD, ICON_XL, RADIUS_LG, RADIUS_MD, RADIUS_SM, SETTINGS_NAV_W, SPACE_4, SPACE_6, SPACE_8,
    SPACE_10, SPACE_12, SPACE_16, TILE,
};
use egui::{
    Color32, FontId, InnerResponse, Margin, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, UiBuilder,
    Vec2, WidgetInfo, accesskit,
};

/// An icon-only button: its label is the accessible name and the tooltip, with the shortcut appended.
#[derive(Debug, Clone, Copy)]
pub struct IconButtonSpec<'a> {
    /// Stable `s-…` id.
    pub id: &'a str,
    /// The glyph.
    pub icon: Icon,
    /// Accessible name and tooltip text.
    pub label: &'a str,
    /// Shortcut shown in the tooltip, e.g. `Ctrl+S`.
    pub shortcut: Option<&'a str>,
    /// Look variant.
    pub variant: ButtonVariant,
    /// Pressed state (toolbar toggles).
    pub active: bool,
    /// Whether it reacts.
    pub enabled: bool,
}

/// Draws a square icon button and returns its response.
pub fn icon_button(ui: &mut Ui, theme: &Theme, spec: &IconButtonSpec<'_>) -> Response {
    icon_button_sized(ui, theme, spec, H_MD)
}

/// Draws an icon button whose side is `side` points (title bars and floating bars use smaller buttons).
pub fn icon_button_sized(ui: &mut Ui, theme: &Theme, spec: &IconButtonSpec<'_>, side: f32) -> Response {
    icon_button_glyph(ui, theme, spec, (side, ICON_MD))
}

/// Draws an icon button of `side` points whose glyph is `glyph` points (`.btn.tool .ic { font-size: 18px }`).
pub fn icon_button_glyph(
    ui: &mut Ui,
    theme: &Theme,
    spec: &IconButtonSpec<'_>,
    (side, glyph): (f32, f32),
) -> Response {
    let image = Some(spec.icon.image(glyph));
    let response = paint_icon_button(ui, theme, spec_look(spec), spec.label, (side, glyph), image);
    a11y::annotate(ui.ctx(), &response, spec.id);
    response.on_hover_text(logic::tooltip_text(spec.label, spec.shortcut))
}

/// A toolbar toggle (`.btn.tool`: 36 px, an 18 px glyph) whose glyph is named ([`crate::icons::named_icon`]); `label` is the accessible name and the
/// tooltip (`.btn.toolbar.active`, the option bar's bold, italic, shadow ...).
pub fn named_toggle(
    ui: &mut Ui,
    theme: &Theme,
    (id, label): (&str, &str),
    icon: &str,
    pressed: bool,
) -> Response {
    let image = crate::icons::named_icon(icon, TOGGLE_GLYPH);
    // `.btn.tool`: a toolbar look, pressed while on
    let look = (ButtonVariant::Toolbar, pressed, true);
    let response = paint_icon_button(ui, theme, look, label, (TOGGLE_SIDE, TOGGLE_GLYPH), image);
    a11y::annotate(ui.ctx(), &response, id);
    response.on_hover_text(label)
}

/// The side of a [`named_toggle`] (`--sx-toolbar-button`).
const TOGGLE_SIDE: f32 = 36.0;
/// Its glyph (`.btn.tool .ic`).
const TOGGLE_GLYPH: f32 = 18.0;

/// The look of an icon button: its variant, whether it is pressed and whether it reacts.
fn spec_look(spec: &IconButtonSpec<'_>) -> (ButtonVariant, bool, bool) {
    (spec.variant, spec.active, spec.enabled)
}

/// The square of an icon button with its glyph, if it has one.
fn paint_icon_button(
    ui: &mut Ui,
    theme: &Theme,
    (variant, active, enabled): (ButtonVariant, bool, bool),
    label: &str,
    (side, glyph): (f32, f32),
    image: Option<egui::Image<'static>>,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), look::get_sense(enabled));
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Button, enabled, label));
    let look = look::get_button_look(
        theme,
        variant,
        active,
        look::get_button_interaction(&response, enabled),
    );
    // Background, glyph centred, focus ring
    ui.painter().rect(
        rect,
        look::get_radius(),
        look.fill,
        Stroke::new(1.0, look.border),
        StrokeKind::Inside,
    );
    let glyph_rect = Rect::from_center_size(rect.center(), Vec2::splat(glyph));
    // A name neither icon set has leaves the button empty
    if let Some(image) = image {
        image.tint(look.text).paint_at(ui, glyph_rect);
    }
    ui.painter().rect_stroke(
        rect.expand(2.0),
        look::get_radius(),
        look.focus,
        StrokeKind::Outside,
    );
    response
}

/// Draws one radio button with its label.
pub fn radio(ui: &mut Ui, theme: &Theme, id: &str, label: &str, selected: bool, enabled: bool) -> Response {
    // A control-high row
    radio_sized(ui, theme, id, label, selected, enabled, H_MD)
}

/// Like [`radio`], but a row `height` high (`.radio { line-height: 18px }` against the control-high row).
pub fn radio_sized(
    ui: &mut Ui,
    theme: &Theme,
    id: &str,
    label: &str,
    selected: bool,
    enabled: bool,
    height: f32,
) -> Response {
    // The label stays on one line
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), get_label_font(), Color32::PLACEHOLDER);
    let size = Vec2::new(16.0 + SPACE_10 + galley.size().x, height);
    radio_laid(ui, theme, (id, label), (selected, enabled), (size, galley))
}

/// The line height of a radio's label (`.radio { line-height: 18px }`).
const RADIO_LINE: f32 = 18.0;

/// A radio whose label wraps in `label_width` points (`.radio { align-items: flex-start }`): the ring sits on the first line and
/// the row is as tall as the label.
pub fn radio_wrapped(
    ui: &mut Ui,
    theme: &Theme,
    id: &str,
    label: &str,
    selected: bool,
    label_width: f32,
) -> Response {
    let mut job = egui::text::LayoutJob::simple(
        label.to_owned(),
        get_label_font(),
        Color32::PLACEHOLDER,
        label_width,
    );
    // One section holds the whole label
    job.sections
        .iter_mut()
        .for_each(|s| s.format.line_height = Some(RADIO_LINE));
    let galley = ui.painter().layout_job(job);
    let size = Vec2::new(16.0 + SPACE_10 + label_width, galley.size().y.max(RADIO_LINE));
    radio_laid(ui, theme, (id, label), (selected, true), (size, galley))
}

/// Draws the ring, the dot and the laid-out label in a box of `size`.
fn radio_laid(
    ui: &mut Ui,
    theme: &Theme,
    (id, label): (&str, &str),
    (selected, enabled): (bool, bool),
    (size, galley): (Vec2, std::sync::Arc<egui::Galley>),
) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, look::get_sense(enabled));
    response.widget_info(|| WidgetInfo::selected(accesskit::Role::RadioButton, enabled, selected, label));
    let interaction = look::get_interaction(&response, enabled);
    let (ring, dot) = look::get_radio_look(theme, selected, interaction);
    // The ring sits in the middle of the first line: the whole row when the label is one line
    let first = get_first_line_middle(rect, galley.size().y);
    let centre = Pos2::new(rect.left() + 8.0, first);
    let painter = ui.painter();
    // `.radio .box`: 16 px, a 1.5 px ring inside the edge, the control fill; `.radio.on .box::after` is an 8 px dot
    painter.circle(centre, 7.25, theme.palette().control_bg, Stroke::new(1.5, ring));
    painter.circle_filled(centre, 4.0, dot);
    painter.circle_stroke(centre, 9.5, look::get_focus_stroke(theme, interaction.focused));
    painter.galley(
        Pos2::new(
            rect.left() + 16.0 + SPACE_10,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        look::get_dimmed(theme.palette().text, enabled),
    );
    a11y::annotate(ui.ctx(), &response, id);
    response
}

/// The middle of the first line of a label `text_height` tall centred in `rect`.
fn get_first_line_middle(rect: Rect, text_height: f32) -> f32 {
    // A one-line label is centred in the row; a wrapped one has its first line at the top
    if text_height <= RADIO_LINE {
        rect.center().y
    } else {
        rect.top() + RADIO_LINE / 2.0
    }
}

/// One option of a radio group.
#[derive(Debug, Clone, Copy)]
pub struct RadioOption<'a> {
    /// Stable `s-…` id.
    pub id: &'a str,
    /// Visible text and accessible name.
    pub label: &'a str,
    /// Whether it can be chosen.
    pub enabled: bool,
}

/// The enabled flags of a radio group's options.
fn get_enabled_flags(options: &[RadioOption<'_>]) -> Vec<bool> {
    options.iter().map(|o| o.enabled).collect()
}

/// Draws a radio group; click or arrow keys change `selected`. Returns whether the selection changed.
pub fn radio_group(
    ui: &mut Ui,
    theme: &Theme,
    id: &str,
    label: &str,
    options: &[RadioOption<'_>],
    selected: &mut usize,
) -> bool {
    // Control-high rows
    radio_group_sized(ui, theme, id, label, options, selected, H_MD)
}

/// Like [`radio_group`], with rows `row_height` high.
pub fn radio_group_sized(
    ui: &mut Ui,
    theme: &Theme,
    id: &str,
    label: &str,
    options: &[RadioOption<'_>],
    selected: &mut usize,
    row_height: f32,
) -> bool {
    let enabled = get_enabled_flags(options);
    let before = *selected;
    let responses = ui
        .scope(|ui| {
            a11y::describe_ui(ui, accesskit::Role::RadioGroup, label, id);
            // One radio per option, vertically stacked
            options
                .iter()
                .enumerate()
                .map(|(i, o)| radio_sized(ui, theme, o.id, o.label, i == before, o.enabled, row_height))
                .collect::<Vec<_>>()
        })
        .inner;
    // A click selects the clicked option
    for (i, r) in responses.iter().enumerate() {
        // Disabled radios never report clicks
        if r.clicked() {
            *selected = i;
        }
    }
    let keys = input::take_group_keys(ui, responses.iter().any(Response::has_focus), false);
    // An arrow, Home or End press moves the selection (and focus) to the next enabled option
    super::collections::apply_group_keys(&responses, &keys, &enabled, selected);
    *selected != before
}

/// Draws a 1px divider; `vertical` runs top to bottom.
pub fn separator(ui: &mut Ui, theme: &Theme, id: &str, vertical: bool) -> Response {
    // A divider is a thin named splitter
    let size = get_separator_size(ui, vertical);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Splitter, true, "Separator"));
    ui.painter().rect_filled(rect, 0.0, theme.palette().separator);
    a11y::annotate(ui.ctx(), &response, id);
    response
}

/// The space at each side of a floating bar's divider (`.vsep { margin: 0 4px }`).
const CAPSULE_SEP_SIDE: f32 = 4.0;

/// The divider between the groups of a floating bar: 1 px wide and `height` high with 4 px at its sides, on the row's middle
/// (20 px in the capsule bars, the whole 32 px row in the option bar).
pub fn capsule_separator(ui: &mut Ui, theme: &Theme, id: &str, height: f32) -> Response {
    // The same space on both sides of the line (`.vsep { margin: 6px 4px }`)
    ui.add_space(CAPSULE_SEP_SIDE);
    let size = Vec2::new(1.0, height);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Splitter, true, "Separator"));
    ui.painter().rect_filled(rect, 0.0, theme.palette().separator);
    a11y::annotate(ui.ctx(), &response, id);
    ui.add_space(CAPSULE_SEP_SIDE);
    response
}

/// The size of a divider: 1px thick, spanning the available width or a control height.
fn get_separator_size(ui: &Ui, vertical: bool) -> Vec2 {
    // A vertical divider is as tall as a control; a horizontal one fills the row
    if vertical {
        Vec2::new(1.0, H_MD)
    } else {
        Vec2::new(ui.available_width().max(1.0), 1.0)
    }
}

/// A settings row: title and description on the left, a switch on the right; the whole row toggles once.
pub fn labeled_switch_row(
    ui: &mut Ui,
    theme: &Theme,
    id: &str,
    label: &str,
    description: &str,
    on: &mut bool,
    enabled: bool,
) -> Response {
    let p = theme.palette();
    let title = ui
        .painter()
        .layout_no_wrap(label.to_owned(), get_label_font(), Color32::PLACEHOLDER);
    let sub = ui.painter().layout_no_wrap(
        description.to_owned(),
        FontId::proportional(12.0),
        Color32::PLACEHOLDER,
    );
    let height = title.size().y + sub.size().y + 2.0 * SPACE_8;
    // The whole row is the click target, so a click anywhere toggles once
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), height), look::get_sense(enabled));
    *on = look::get_toggled(*on, response.clicked());
    let value = *on;
    response.widget_info(|| WidgetInfo::selected(accesskit::Role::Switch, enabled, value, label));
    let look = look::get_toggle_look(
        theme,
        ToggleKind::Switch,
        value,
        look::get_interaction(&response, enabled),
    );
    // Texts at the left, the track vertically centred at the right
    let painter = ui.painter();
    painter.galley(Pos2::new(rect.left(), rect.top() + SPACE_8), title, look.text);
    painter.galley(
        Pos2::new(rect.left(), rect.bottom() - SPACE_8 - sub.size().y),
        sub,
        look::get_dimmed(p.text_secondary, enabled),
    );
    let track_size = get_toggle_size(ToggleKind::Switch);
    let track = Rect::from_min_size(
        Pos2::new(rect.right() - track_size.x, rect.center().y - track_size.y / 2.0),
        track_size,
    );
    paint_track(ui, track, ToggleKind::Switch, value, &look);
    ui.painter()
        .rect_stroke(track.expand(2.0), 9.0, look.focus, StrokeKind::Outside);
    a11y::annotate(ui.ctx(), &response, id);
    a11y::set_description(ui.ctx(), &response, description);
    response
}

/// The line height of a switch row's label (`.switch-row { line-height: 18px }`).
const SWITCH_LINE: f32 = 18.0;

/// A bordered switch row (`.switch-row`): the label on the left, a switch on the right, `8px 12px` padding, the control fill, a
/// 1 px border and the small radius, as wide as the room; the whole row toggles once. `on` flips on a click.
pub fn switch_row(
    ui: &mut Ui,
    theme: &Theme,
    id: &str,
    label: &str,
    on: &mut bool,
    enabled: bool,
) -> Response {
    let p = theme.palette();
    let track_size = get_toggle_size(ToggleKind::Switch);
    // The label wraps in what the padding, the border, the switch and the 10 px between them leave
    let room = ui.available_width() - 2.0 * SPACE_12 - 2.0 - track_size.x - SPACE_10;
    let mut job =
        egui::text::LayoutJob::simple(label.to_owned(), get_label_font(), Color32::PLACEHOLDER, room);
    job.sections[0].format.line_height = Some(SWITCH_LINE);
    let title = ui.painter().layout_job(job);
    // The text lines or the track, whichever is taller, inside the padding and the border
    let height = title.size().y.max(SWITCH_LINE).max(track_size.y) + 2.0 * SPACE_8 + 2.0;
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), height), look::get_sense(enabled));
    *on = look::get_toggled(*on, response.clicked());
    let value = *on;
    response.widget_info(|| WidgetInfo::selected(accesskit::Role::Switch, enabled, value, label));
    let look = look::get_toggle_look(
        theme,
        ToggleKind::Switch,
        value,
        look::get_interaction(&response, enabled),
    );
    // The row: a hovered one takes the hover fill, a disabled one is dimmed
    let fill = if response.hovered() && enabled {
        p.control_hover
    } else {
        p.control_bg
    };
    ui.painter().rect(
        rect,
        RADIUS_SM,
        look::get_dimmed(fill, enabled),
        Stroke::new(1.0, look::get_dimmed(p.border, enabled)),
        StrokeKind::Inside,
    );
    // The label at the left, the track vertically centred at the right
    ui.painter().galley(
        Pos2::new(
            rect.left() + SPACE_12 + 1.0,
            // egui sets the glyphs on the bottom of their line, CSS in its middle: a pixel higher
            rect.center().y - title.size().y / 2.0 - 1.0,
        ),
        title,
        look.text,
    );
    let track = Rect::from_min_size(
        Pos2::new(
            rect.right() - SPACE_12 - 1.0 - track_size.x,
            rect.center().y - track_size.y / 2.0,
        ),
        track_size,
    );
    paint_track(ui, track, ToggleKind::Switch, value, &look);
    ui.painter()
        .rect_stroke(rect.expand(2.0), RADIUS_SM, look.focus, StrokeKind::Outside);
    a11y::annotate(ui.ctx(), &response, id);
    response
}

/// The side of an accent swatch (`.sx-accent-swatch`).
const SWATCH_SIDE: f32 = 26.0;

/// A square colour swatch you can pick (`.sx-accent-swatch`: 26 px, 7 px radius; the chosen one has a 2 px outline 2 px away in
/// the text colour; a disabled one is half transparent). `hex` is the colour it shows and its accessible name.
pub fn accent_swatch(
    ui: &mut Ui,
    theme: &Theme,
    id: &str,
    hex: &str,
    color: Color32,
    selected: bool,
    enabled: bool,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(SWATCH_SIDE), look::get_sense(enabled));
    response.widget_info(|| WidgetInfo::selected(accesskit::Role::RadioButton, enabled, selected, hex));
    // A disabled swatch is half transparent
    let shown = if enabled { color } else { color.gamma_multiply(0.5) };
    ui.painter().rect_filled(rect, 7.0, shown);
    // The chosen one is ringed
    if selected {
        ui.painter().rect_stroke(
            rect.expand(3.0),
            9.0,
            Stroke::new(2.0, look::get_dimmed(theme.palette().text, enabled)),
            StrokeKind::Outside,
        );
    }
    a11y::annotate(ui.ctx(), &response, id);
    response
}

/// A big square tile (capture mode picker, tool grid): an icon with a caption under it.
pub fn tile(
    ui: &mut Ui,
    theme: &Theme,
    id: &str,
    icon: Icon,
    label: &str,
    selected: bool,
    enabled: bool,
) -> Response {
    // A tile is a square picker button: look follows the selection
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(TILE + SPACE_16), look::get_sense(enabled));
    response.widget_info(|| WidgetInfo::selected(accesskit::Role::Button, enabled, selected, label));
    let look = look::get_button_look(
        theme,
        ButtonVariant::Picker,
        selected,
        look::get_interaction(&response, enabled),
    );
    // Card background, icon above the caption, focus ring
    let painter = ui.painter();
    painter.rect(
        rect,
        RADIUS_LG,
        look.fill,
        Stroke::new(1.0, look.border),
        StrokeKind::Inside,
    );
    let glyph = Rect::from_center_size(
        rect.center_top() + Vec2::new(0.0, SPACE_12 + ICON_MD / 2.0),
        Vec2::splat(ICON_MD),
    );
    icon.image(ICON_MD).tint(look.text).paint_at(ui, glyph);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), FontId::proportional(11.0), look.text);
    let at = Pos2::new(
        rect.center().x - galley.size().x / 2.0,
        rect.bottom() - SPACE_8 - galley.size().y,
    );
    ui.painter().galley(at, galley, look.text);
    ui.painter()
        .rect_stroke(rect.expand(2.0), RADIUS_LG, look.focus, StrokeKind::Outside);
    a11y::annotate(ui.ctx(), &response, id);
    response
}

/// The space between the rows of a card (`.card { gap: 12px }`).
const CARD_GAP: f32 = SPACE_12;

/// A bordered card surface around `add_contents`: 8 px corners, 16 px of padding, rows 12 px apart (`.card`).
pub fn card<R>(ui: &mut Ui, theme: &Theme, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    card_padded(ui, theme, SPACE_16, add_contents)
}

/// A [`card`] with `padding` points of room inside its border instead of 16 (`.tool-monitor-panel { padding: 14px }`).
pub fn card_padded<R>(
    ui: &mut Ui,
    theme: &Theme,
    padding: f32,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    let p = theme.palette();
    egui::Frame::new()
        .fill(p.bg_card)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(RADIUS_MD)
        .inner_margin(padding)
        .show(ui, |ui| {
            // The rows of the card sit a card gap apart, whatever the page's own spacing is
            ui.spacing_mut().item_spacing.y = CARD_GAP;
            add_contents(ui)
        })
}

/// A card laid out as one row (`.card.tool-inspect-head`: `flex-direction: row; align-items: center; gap: 12px; padding: 12px`): its
/// parts sit on one middle line, 12 px apart.
pub fn card_row<R>(ui: &mut Ui, theme: &Theme, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    let p = theme.palette();
    egui::Frame::new()
        .fill(p.bg_card)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(RADIUS_MD)
        .inner_margin(SPACE_12)
        .show(ui, |ui| {
            // The card spans the width it is given; its parts keep a card gap between them
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.x = CARD_GAP;
            ui.horizontal(add_contents).inner
        })
}

/// The space between a field's label, its control and its hint (`.field { gap: 6px }`).
const FIELD_GAP: f32 = SPACE_6;
/// The line height of a field's label: the design's body line (`--sx-text-body-line`).
const FIELD_LABEL_LINE: f32 = 18.0;
/// The size and line height of a field's hint (`.field .hint { font-size: 12px; line-height: 16px }`).
const FIELD_HINT_SIZE: f32 = 12.0;
/// The line height of a field's hint.
const FIELD_HINT_LINE: f32 = 16.0;

/// A field with its label above (`.field`): the 13 px / 500 label, the control 6 px under it (what `add_control` draws) and, when there is
/// one, the 12 px tertiary hint 6 px under that. The label is painted text, not a widget: the control keeps its own accessible name.
pub fn field<R>(
    ui: &mut Ui,
    theme: &Theme,
    label: &str,
    hint: Option<&str>,
    add_control: impl FnOnce(&mut Ui) -> R,
) -> R {
    let p = theme.palette();
    // The column's own gap is the field's: label, control and hint are 6 px apart
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = FIELD_GAP;
        ui.add(egui::Label::new(
            egui::RichText::new(label)
                .font(crate::fonts::font(13.0, 500))
                .color(p.text)
                .line_height(Some(FIELD_LABEL_LINE)),
        ));
        let control = add_control(ui);
        // The hint is optional
        hint.iter().for_each(|hint| {
            ui.add(egui::Label::new(
                egui::RichText::new(*hint)
                    .font(crate::fonts::font(FIELD_HINT_SIZE, 400))
                    .color(p.text_tertiary)
                    .line_height(Some(FIELD_HINT_LINE)),
            ));
        });
        control
    })
    .inner
}

/// Narrowest label column of a form row (`.row { grid-template-columns: minmax(150px, 230px) … }`).
const ROW_LABEL_MIN: f32 = 150.0;
/// Widest label column of a form row.
const ROW_LABEL_MAX: f32 = 230.0;
/// Space between the label column and the control (`.row { gap: 8px 16px }`).
const ROW_GAP: f32 = 16.0;

/// The width of the label column of a row `available` points wide: 230 px, down to 150 px in a narrow row.
fn get_label_column(available: f32) -> f32 {
    // The control column keeps what the gap leaves; the label column never leaves its range
    (available - ROW_GAP).clamp(ROW_LABEL_MIN, ROW_LABEL_MAX)
}

/// A form row (`.row`): the label in a column on the left, vertically centred on the control that `add_control` draws
/// 16 px to its right. The label is painted, not a widget: the control keeps its own accessible name.
pub fn form_row<R>(
    ui: &mut Ui,
    theme: &Theme,
    label: &str,
    add_control: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    render_form_row(ui, theme, (label, false), add_control)
}

/// A [`form_row`] whose label is also a node of the accessibility tree (the rows of a tool window, which tests read in order).
pub(super) fn form_row_named<R>(
    ui: &mut Ui,
    theme: &Theme,
    label: &str,
    add_control: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    // The label's box publishes its words; a plain `form_row` publishes nothing
    render_form_row(ui, theme, (label, true), add_control)
}

/// The row both forms draw; `named` also publishes the label's words as a node.
fn render_form_row<R>(
    ui: &mut Ui,
    theme: &Theme,
    (label, named): (&str, bool),
    add_control: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    let column = get_label_column(ui.available_width());
    let ink = theme.palette().text_secondary;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = ROW_GAP;
        // The label wraps inside its column; the row centres the label's box on the control
        let galley = ui
            .painter()
            .layout(label.to_owned(), crate::fonts::font(13.0, 500), ink, column);
        let (rect, response) = ui.allocate_exact_size(Vec2::new(column, galley.size().y), Sense::hover());
        // Only a named row's label is a node
        named.then(|| response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Label, true, label)));
        let control = add_control(ui);
        // A control taller than the first line (a box with a hint under it) makes the row taller: the label is centred on the whole row,
        // so it is painted once the row's height is known
        let middle = ui.min_rect().center().y;
        ui.painter().galley(
            egui::pos2(rect.left(), middle - galley.size().y / 2.0),
            galley,
            ink,
        );
        control
    })
}

/// Inner padding of the navigation column (`.shell > .nav { padding: 12px }`).
const NAV_PADDING: i8 = 12;
/// Padding of the page (`.shell > .page { padding: 20px 24px 28px }`).
const PAGE_MARGIN: Margin = Margin {
    left: 24,
    right: 24,
    top: 20,
    bottom: 28,
};
/// Space between the title and the cards of a page, and between the cards (`.shell > .page { gap: 16px }`).
const PAGE_GAP: f32 = SPACE_16;

/// Makes the scroll bars of `ui` (and of what is drawn in it) stay visible while their content overflows, instead of showing only under the pointer.
///
/// The old windows are Chromium: a panel taller than its window always shows its bar. egui's default bar is floating and invisible until hovered.
pub fn visible_scroll_bars(ui: &mut Ui) {
    ui.spacing_mut().scroll = egui::style::ScrollStyle::thin();
}

/// A link in running text (`button.link`: no border, the link colour, no underline): `size` is the font size, the label is the accessible
/// name; the pointer turns to a hand over it.
pub fn text_link(ui: &mut Ui, theme: &Theme, id: &str, label: &str, size: f32) -> Response {
    let text = egui::RichText::new(label)
        .size(size)
        .color(theme.palette().text_link);
    let response = ui
        .add(egui::Label::new(text).sense(Sense::click()).selectable(false))
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    // The link is a named button for readers and tests
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Button, true, label));
    a11y::annotate(ui.ctx(), &response, id);
    response
}

/// A vertical scroll area with the look of Chromium's classic bar in the old windows: a 15 px track at the right edge that is always
/// drawn while the content overflows, with an 8 px handle 4 px inside it (`s-shell-03`: dark track 45, handle 107; light track 250,
/// handle 193). The track takes its 15 px from the area's width, as the old bar did. Returns what `add_contents` returns.
pub fn classic_scroll_area<R>(
    ui: &mut Ui,
    theme: &Theme,
    max_height: f32,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> R {
    classic_scroll(ui, theme, max_height, |area, ui| area.show(ui, add_contents))
}

/// [`classic_scroll_area`] over `rows` equal rows of `row_height` that only lays out the rows in view (a long grid: the emoji
/// picker). `add_rows` draws the rows of the range it is given.
pub fn classic_scroll_rows<R>(
    ui: &mut Ui,
    theme: &Theme,
    max_height: f32,
    (row_height, rows): (f32, usize),
    add_rows: impl FnOnce(&mut Ui, std::ops::Range<usize>) -> R,
) -> R {
    classic_scroll(ui, theme, max_height, |area, ui| {
        // The rows keep their height inside a scrolling body: that body scrolls, the grid does not shrink to its viewport
        let area = area.min_scrolled_height(max_height);
        area.show_rows(ui, row_height, rows, add_rows)
    })
}

/// Fills the track of a [`classic_scroll`] bar right of the viewport `inner`, with the line at each of its sides.
fn paint_classic_track(
    ui: &Ui,
    slot: egui::layers::ShapeIdx,
    inner: Rect,
    (track, line_left, line_right): (u8, u8, u8),
) {
    let rect = Rect::from_min_size(
        Pos2::new(inner.right(), inner.top()),
        Vec2::new(15.0, inner.height()),
    );
    // The track, then the line at each of its sides
    let line = |x: f32, grey: u8| {
        egui::Shape::rect_filled(
            Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(1.0, rect.height())),
            0.0,
            Color32::from_gray(grey),
        )
    };
    ui.painter().set(
        slot,
        egui::Shape::Vec(vec![
            egui::Shape::rect_filled(rect, 0.0, Color32::from_gray(track)),
            line(rect.left(), line_left),
            line(rect.right() - 1.0, line_right),
        ]),
    );
}

/// The classic bar around whatever `run` shows in the scroll area it is given.
pub(super) fn classic_scroll<R>(
    ui: &mut Ui,
    theme: &Theme,
    max_height: f32,
    run: impl FnOnce(egui::ScrollArea, &mut Ui) -> egui::scroll_area::ScrollAreaOutput<R>,
) -> R {
    // Chromium's two palettes: the track, the handle and the handle under the pointer and while dragged
    let (track, handle, hover, drag) = match theme.mode {
        crate::theme::Mode::Dark => (45, 107, 125, 166),
        crate::theme::Mode::Light => (250, 193, 168, 120),
    };
    // The 1 px lines Chromium draws at the track's two sides (old pictures: dark 61 and 81, light 232 and 237)
    let (line_left, line_right) = match theme.mode {
        crate::theme::Mode::Dark => (61, 81),
        crate::theme::Mode::Light => (232, 237),
    };
    // The track is painted below the area, in a slot kept now and filled once the area's size is known
    let slot = ui.painter().add(egui::Shape::Noop);
    let output = ui
        .scope(|ui| {
            // A solid bar: 4 px before the handle, the 8 px handle, 3 px after it
            ui.spacing_mut().scroll = egui::style::ScrollStyle {
                bar_width: 8.0,
                bar_inner_margin: 4.0,
                bar_outer_margin: 3.0,
                handle_min_length: 20.0,
                // The theme's edge fade (none): Chromium's bar does not fade the rows it cuts
                fade: ui.spacing().scroll.fade,
                ..egui::style::ScrollStyle::solid()
            };
            let visuals = ui.visuals_mut();
            visuals.extreme_bg_color = Color32::from_gray(track);
            visuals.widgets.inactive.bg_fill = Color32::from_gray(handle);
            visuals.widgets.hovered.bg_fill = Color32::from_gray(hover);
            visuals.widgets.active.bg_fill = Color32::from_gray(drag);
            // The handle's corners (the area's own track column shares them)
            visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(3);
            visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(3);
            visuals.widgets.active.corner_radius = egui::CornerRadius::same(3);
            let area = egui::ScrollArea::vertical()
                // The viewport spans the width, so the bar sits at the area's right edge
                .auto_shrink([false, true])
                .max_height(max_height);
            run(area, ui)
        })
        .inner;
    // Only an overflowing area has a bar; its track is the 15 px right of the viewport
    if output.content_size.y > output.inner_rect.height() {
        paint_classic_track(ui, slot, output.inner_rect, (track, line_left, line_right));
    }
    output.inner
}

/// The navigation column of a settings window (`.shell > .nav`): 240 px wide with its border, on the panel colour, its
/// content inside the padding. `id` names the panel.
pub fn settings_nav<N>(ui: &mut Ui, theme: &Theme, id: &str, add_nav: impl FnOnce(&mut Ui) -> N) -> N {
    let frame = egui::Frame::new().fill(theme.palette().bg_panel);
    // The width is the column's; the padding is inside the scrolled content, so the whole column (the search box too) scrolls and its
    // bar runs the column's full height, as in the old window
    egui::Panel::left(id)
        .exact_size(SETTINGS_NAV_W)
        .frame(frame)
        .show(ui, |ui| {
            let height = ui.available_height();
            classic_scroll_area(ui, theme, height, |ui| {
                egui::Frame::NONE
                    .inner_margin(NAV_PADDING)
                    .show(ui, add_nav)
                    .inner
            })
        })
        .inner
}

/// The page of a settings window (`.shell > .page`): the rest of the window on its own background, scrolling as a
/// whole with the classic 15 px bar at its right edge (the old page is Chromium's, so the cards lose those 15 px), `add_page`
/// inside the page padding with its rows a page gap apart.
pub fn settings_page<P>(ui: &mut Ui, theme: &Theme, add_page: impl FnOnce(&mut Ui) -> P) -> P {
    // No panel fill: the page shows the window background; the padding is inside the scrolled content
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE)
        .show(ui, |ui| {
            let height = ui.available_height();
            // The bar stays on screen while the page overflows, as the old page's did
            classic_scroll_area(ui, theme, height, |ui| {
                egui::Frame::NONE
                    .inner_margin(PAGE_MARGIN)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = PAGE_GAP;
                        add_page(ui)
                    })
                    .inner
            })
        })
        .inner
}

/// Size of the icon of a page title (`.shell .page-title .ic { font-size: 20px }`).
const TITLE_ICON: f32 = ICON_XL;
/// Space between the icon and the name of a page title (`.page-title { gap: 10px }`).
const TITLE_GAP: f32 = SPACE_10;
/// Font size of a page title (`.page-title { font-size: 18px }`).
const TITLE_FONT: f32 = 18.0;

/// The title of a settings page (`.page-title`): its accent icon, then its name, one 20 px line.
pub fn page_title(ui: &mut Ui, theme: &Theme, icon: Icon, title: &str) -> Response {
    let p = theme.palette();
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), TITLE_ICON), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Heading, true, title));
    // The icon at the line's left edge, the name after the gap, centred on the line
    let glyph = Rect::from_min_size(rect.min, Vec2::splat(TITLE_ICON));
    icon.image(TITLE_ICON)
        .tint(theme.accent.start)
        .paint_at(ui, glyph);
    let galley = ui
        .painter()
        .layout_no_wrap(title.to_owned(), crate::fonts::font(TITLE_FONT, 600), p.text);
    let at = Pos2::new(
        rect.left() + TITLE_ICON + TITLE_GAP,
        rect.center().y - galley.size().y / 2.0,
    );
    ui.painter().galley(at, galley, p.text);
    response
}

/// A panel heading: a title on the left and `trailing` (buttons, counters) on the right.
pub fn panel_head<R>(
    ui: &mut Ui,
    theme: &Theme,
    id: &str,
    title: &str,
    trailing: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    let p = theme.palette();
    ui.horizontal(|ui| {
        let response = ui.label(
            egui::RichText::new(title)
                .family(crate::fonts::weight_family(600))
                .color(p.text),
        );
        response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Heading, true, title));
        a11y::annotate(ui.ctx(), &response, id);
        // Trailing content is right-aligned
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), trailing)
            .inner
    })
}

/// Severity of a status icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusKind {
    /// Done, OK.
    Success,
    /// Needs attention.
    Warning,
    /// Failed.
    Error,
    /// Neutral information.
    Info,
}

/// The glyph and colour of a status kind.
fn get_status_look(theme: &Theme, kind: StatusKind) -> (Icon, Color32) {
    let p = theme.palette();
    // Each severity has its own glyph and palette colour
    match kind {
        StatusKind::Success => (Icon::CircleCheck, p.success),
        StatusKind::Warning => (Icon::TriangleAlert, p.warning),
        StatusKind::Error => (Icon::CircleX, p.error),
        StatusKind::Info => (Icon::Info, p.info),
    }
}

/// A coloured status glyph named by `label` (screen readers get the meaning, not the colour).
pub fn status_icon(ui: &mut Ui, theme: &Theme, id: &str, kind: StatusKind, label: &str) -> Response {
    // The glyph and colour follow the severity; the label is the accessible name
    let (icon, color) = get_status_look(theme, kind);
    let response = ui.add(icon.image(ICON_MD).tint(color));
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Image, true, label));
    a11y::annotate(ui.ctx(), &response, id);
    response
}

/// An empty-state block: a big muted icon, a title and a description, centred.
pub fn empty_block(
    ui: &mut Ui,
    theme: &Theme,
    id: &str,
    icon: Icon,
    title: &str,
    description: &str,
) -> Response {
    // The kit's `.empty`: glyph, title and hint stacked and centred, 8 apart, inside 32 points above and below
    let p = theme.palette();
    ui.vertical_centered(|ui| {
        a11y::describe_ui(ui, accesskit::Role::Group, title, id);
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.add_space(EMPTY_PAD);
        ui.add(icon.image(EMPTY_GLYPH).tint(p.text_tertiary));
        ui.add_space(SPACE_8);
        // The words keep 16 points from the sides (`.empty { padding: 32px 16px }`)
        let inner = (ui.available_width() - 2.0 * EMPTY_SIDE).max(0.0);
        ui.allocate_ui_with_layout(
            Vec2::new(inner, 0.0),
            egui::Layout::top_down(egui::Align::Center),
            |ui| {
                ui.label(
                    egui::RichText::new(title)
                        .font(crate::fonts::font(14.0, 600))
                        .color(p.text)
                        .line_height(Some(EMPTY_TITLE_LINE)),
                );
                render_empty_hint(ui, p.text_secondary, description);
            },
        );
        ui.add_space(EMPTY_PAD);
    })
    .response
}

/// An [`empty_block`] as the windows that draw it with a 28 px glyph do: the hint is a node of its own, on an 18 px line.
pub fn empty_block_hinted(
    ui: &mut Ui,
    theme: &Theme,
    (id, hint_id): (&str, &str),
    icon: Icon,
    (title, hint): (&str, &str),
) {
    let p = theme.palette();
    // Glyph, title and hint, 8 apart and centred
    ui.vertical_centered(|ui| {
        a11y::describe_ui(ui, accesskit::Role::Group, title, id);
        ui.spacing_mut().item_spacing.y = SPACE_8;
        ui.add_space(EMPTY_PAD);
        ui.add(icon.image(EMPTY_SMALL_GLYPH).tint(p.text_tertiary));
        ui.label(
            egui::RichText::new(title)
                .font(crate::fonts::font(14.0, 600))
                .color(p.text)
                .line_height(Some(EMPTY_TITLE_LINE)),
        );
        render_hinted_line(ui, theme, hint_id, hint);
    });
}

/// The hint of [`empty_block_hinted`], found by its own id; nothing without one.
fn render_hinted_line(ui: &mut Ui, theme: &Theme, id: &str, hint: &str) {
    // A block without a hint is its glyph and title only
    if hint.is_empty() {
        return;
    }
    let words = egui::RichText::new(hint)
        .size(12.0)
        .color(theme.palette().text_secondary)
        .line_height(Some(EMPTY_TITLE_LINE));
    let line = ui.label(words);
    a11y::annotate(ui.ctx(), &line, id);
    a11y::set_label(ui.ctx(), &line, hint);
}

/// The glyph of [`empty_block_hinted`].
const EMPTY_SMALL_GLYPH: f32 = 28.0;

/// Space above and below an empty block.
const EMPTY_PAD: f32 = 32.0;
/// Space between an empty block's words and its sides.
const EMPTY_SIDE: f32 = 16.0;
/// The side of an empty block's glyph.
const EMPTY_GLYPH: f32 = 36.0;
/// The line height of its title (the body line, `.empty .t`).
const EMPTY_TITLE_LINE: f32 = 18.0;
/// The widest an empty block's hint runs before it wraps.
const EMPTY_HINT_WIDTH: f32 = 360.0;

/// The hint line of an empty block, left out when there is none.
fn render_empty_hint(ui: &mut Ui, colour: egui::Color32, hint: &str) {
    // No words, no line and no gap
    if hint.is_empty() {
        return;
    }
    ui.add_space(SPACE_8);
    let width = EMPTY_HINT_WIDTH.min(ui.available_width());
    ui.allocate_ui_with_layout(
        Vec2::new(width, 0.0),
        egui::Layout::top_down(egui::Align::Center),
        |ui| {
            ui.label(egui::RichText::new(hint).size(12.0).color(colour));
        },
    );
}

/// A thick horizontal rule that separates the groups of a navigation list, inset `inset` points on both sides.
pub fn rule(ui: &mut Ui, theme: &Theme, id: &str, inset: f32) -> Response {
    // Above the line, the line, below the line
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), RULE_H), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Splitter, true, "Separator"));
    let line = Rect::from_min_max(
        Pos2::new(rect.left() + inset, rect.top() + RULE_GAP_TOP),
        Pos2::new(rect.right() - inset, rect.top() + RULE_GAP_TOP + RULE_LINE),
    );
    ui.painter().rect_filled(line, 0.0, theme.palette().text);
    a11y::annotate(ui.ctx(), &response, id);
    response
}

/// Space above a rule's line.
const RULE_GAP_TOP: f32 = 5.0;
/// Thickness of a rule's line.
const RULE_LINE: f32 = 2.0;
/// Total height of a rule: space, line, space.
const RULE_H: f32 = 13.0;

/// The corner radius and the glyph size of a tile of `size` px: `.tile` (44 px: radius 8, glyph 22) and `.tile.sm` (32 px: radius 6,
/// glyph 16) of the design.
pub(super) fn get_tile_metrics(size: f32) -> (f32, f32) {
    // The small tile is the one that is not wider than 32 px
    if size <= SMALL_TILE {
        (RADIUS_SM, 16.0)
    } else {
        (RADIUS_MD, 22.0)
    }
}

/// The side of `.tile.sm`.
const SMALL_TILE: f32 = 32.0;

/// A rounded square of the accent tint with an accent glyph (`.tile`: window headings, the head of a popup); `size` is 44 or 32.
pub fn icon_tile(ui: &mut Ui, theme: &Theme, icon: Icon, size: f32) -> Response {
    let (_, glyph_size) = get_tile_metrics(size);
    paint_tile(ui, theme, Some(icon.image(glyph_size)), size)
}

/// An [`icon_tile`] whose glyph is named ([`crate::icons::named_icon`]); an unknown name leaves the tile empty.
pub fn icon_tile_named(ui: &mut Ui, theme: &Theme, name: &str, size: f32) -> Response {
    let (_, glyph_size) = get_tile_metrics(size);
    paint_tile(ui, theme, crate::icons::named_icon(name, glyph_size), size)
}

/// The tinted square with its glyph, if it has one, centred in the accent colour.
fn paint_tile(ui: &mut Ui, theme: &Theme, image: Option<egui::Image<'static>>, size: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let (radius, glyph_size) = get_tile_metrics(size);
    ui.painter().rect_filled(rect, radius, theme.accent.subtle);
    let glyph = Rect::from_center_size(rect.center(), Vec2::splat(glyph_size));
    // Nothing is drawn for a glyph that is not bundled
    if let Some(image) = image {
        image.tint(theme.accent.start).paint_at(ui, glyph);
    }
    response
}

/// A solid accent badge with a white glyph (the title bar's logo).
pub fn logo_badge(ui: &mut Ui, theme: &Theme, icon: Icon, size: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    // The badge, then a glyph at 70% of it in the middle
    ui.painter().rect_filled(rect, 4.0, theme.accent.start);
    let glyph = Rect::from_center_size(rect.center(), Vec2::splat(size * 0.7));
    icon.image(size * 0.7).tint(Color32::WHITE).paint_at(ui, glyph);
    response
}

/// Height of the text column of a heading block: the 24 px title line, 8 px, the 18 px description line.
const HEADING_TEXT_H: f32 = 24.0 + 8.0 + 18.0;

/// A heading block: an accent icon tile on the left, a large title and a muted description beside it (`.h.g12`: the tile is
/// centred against the text column, which is the 24 px title line, 8 px, then the 18 px description line).
pub fn heading_block(
    ui: &mut Ui,
    theme: &Theme,
    id: &str,
    icon: Icon,
    title: &str,
    description: &str,
) -> Response {
    let p = theme.palette();
    // Tile on the left, the title over the description on the right
    let block = ui.horizontal(|ui| {
        a11y::describe_ui(ui, accesskit::Role::Group, title, id);
        // The row is as high as the text column from the start, so the tile (placed first) is centred against it
        ui.set_min_height(HEADING_TEXT_H);
        icon_tile(ui, theme, icon, TILE);
        ui.add_space(SPACE_4);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = SPACE_8;
            ui.label(
                egui::RichText::new(title)
                    .size(18.0)
                    .line_height(Some(24.0))
                    .family(crate::fonts::weight_family(600))
                    .color(p.text),
            );
            ui.label(
                egui::RichText::new(description)
                    .size(13.0)
                    .line_height(Some(18.0))
                    .color(p.text_secondary),
            );
        });
        ui.unique_id()
    });
    // The block's rectangle is known only now, so the node gets it here
    a11y::set_bounds(ui.ctx(), block.inner, block.response.rect);
    block.response
}

/// The text size of a key cap (`.kbd { font: 500 11px/1 }`).
pub(crate) const CAP_TEXT: f32 = 11.0;

/// A keyboard key cap (`Ctrl`, `S`) for shortcut hints.
pub fn kbd(ui: &mut Ui, theme: &Theme, text: &str) -> Response {
    let p = theme.palette();
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        crate::fonts::font(CAP_TEXT, 500),
        p.text_secondary,
    );
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(galley.size().x + 2.0 * SPACE_6, 20.0), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Label, true, text));
    // Cap with a border that is 2 px at the bottom, text centred
    ui.painter().rect(
        rect,
        4.0,
        p.control_bg,
        Stroke::new(1.0, p.control_border),
        StrokeKind::Inside,
    );
    ui.painter().hline(
        rect.shrink2(Vec2::new(2.0, 0.0)).x_range(),
        rect.bottom() - 1.5,
        Stroke::new(1.0, p.control_border),
    );
    ui.painter().galley(
        Pos2::new(
            rect.center().x - galley.size().x / 2.0,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        p.text_secondary,
    );
    response
}

/// Padding inside a capsule (`.capsule-bar { padding: 4px }`).
const CAPSULE_PAD: i8 = 4;
/// Room between the parts of a button of a capsule (`.btn.sm { padding: 0 10px; gap: 6px }`).
const CAPSULE_BUTTON: (f32, f32) = (10.0, 6.0);
/// The size of the words of a button of a capsule (`.btn.sm { font-size: 12px }`).
const CAPSULE_FONT: f32 = 12.0;
/// The share of the error colour an outlined glyph keeps while its source is off (`opacity: .6`).
const STRUCK_OPACITY: f32 = 0.6;

/// The pill of a floating toolbar (`.capsule-bar`): the raised surface at 92 %, the strong border, the large radius and the
/// medium shadow.
pub fn capsule_frame(theme: &Theme) -> egui::Frame {
    let p = theme.palette();
    let shadow = crate::shadow::get_frame_shadow(crate::shadow::get_shadow_token(
        theme,
        crate::shadow::Elevation::Md,
    ));
    egui::Frame::new()
        .fill(p.bg_elevated.gamma_multiply(0.92))
        .stroke(Stroke::new(1.0, p.border_strong))
        .corner_radius(RADIUS_LG)
        .shadow(shadow)
        .inner_margin(egui::Margin::same(CAPSULE_PAD))
}

/// A button of a capsule (`.capsule-bar .btn.sm`).
#[derive(Debug, Clone, Copy)]
pub struct CapsuleButtonSpec<'a> {
    /// Stable `s-…` id.
    pub id: &'a str,
    /// Accessible name and tooltip.
    pub label: &'a str,
    /// The glyph.
    pub icon: Icon,
    /// Words painted beside the glyph.
    pub text: Option<&'a str>,
    /// `.btn.icon`: a 28 px square around a glyph of this size.
    pub square: Option<f32>,
    /// `Ghost`, `Danger` or `Primary`.
    pub variant: ButtonVariant,
    /// The `.active` state of a ghost button.
    pub active: bool,
    /// The glyph is dimmed and struck through: the source it stands for is off.
    pub struck: bool,
    /// Whether it can be pressed.
    pub enabled: bool,
}

/// The ink of a capsule button. The old `.btn.ghost` rule follows `.btn.active` in the style sheet: it takes away the accent
/// fill of an active ghost button and leaves its `--sx-accent-fg` ink.
fn get_capsule_ink(theme: &Theme, spec: &CapsuleButtonSpec<'_>, flat: Color32) -> Color32 {
    // Only an active ghost button changes its ink
    if spec.active && spec.variant == ButtonVariant::Ghost {
        look::get_dimmed(theme.accent.foreground, spec.enabled)
    } else {
        flat
    }
}

/// The width of a capsule button whose words are `words` wide, and the size of its glyph.
fn get_capsule_size(square: Option<f32>, words: Option<f32>) -> (f32, f32) {
    let (pad, gap) = CAPSULE_BUTTON;
    let text = words.map_or(0.0, |w| gap + w);
    // A square button is as wide as it is high; any other holds its glyph, its words and the padding and border
    square.map_or((2.0 * pad + 2.0 + ICON_MD + text, ICON_MD), |glyph| (H_SM, glyph))
}

/// The diagonal stroke across a struck glyph.
fn paint_strike(ui: &Ui, centre: Pos2, ink: Color32) {
    let half = egui::vec2(5.0, -5.0);
    ui.painter()
        .line_segment([centre - half, centre + half], Stroke::new(2.0, ink));
}

/// Draws a capsule button and returns its response.
pub fn capsule_button(ui: &mut Ui, theme: &Theme, spec: &CapsuleButtonSpec<'_>) -> Response {
    let font = crate::fonts::font(CAPSULE_FONT, 500);
    let words = spec.text.map(|text| {
        ui.painter()
            .layout_no_wrap(text.to_owned(), font.clone(), Color32::PLACEHOLDER)
    });
    let (width, glyph) = get_capsule_size(spec.square, words.as_ref().map(|g| g.size().x));
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, H_SM), look::get_sense(spec.enabled));
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Button, spec.enabled, spec.label));
    // The active state is the ink's, not the fill's: the look is taken without it
    let look = look::get_button_look(
        theme,
        spec.variant,
        false,
        look::get_button_interaction(&response, spec.enabled),
    );
    let ink = get_capsule_ink(theme, spec, look.text);
    crate::gradient::render_fill(ui.painter(), rect, look::get_radius(), look.fill, look.gradient);
    ui.painter().rect_stroke(
        rect,
        look::get_radius(),
        Stroke::new(1.0, look.border),
        StrokeKind::Inside,
    );
    // With words the glyph stands left of them, else in the middle
    let left = words.as_ref().map_or(rect.center().x - glyph / 2.0, |_| {
        rect.left() + CAPSULE_BUTTON.0 + 1.0
    });
    let at = Rect::from_min_size(Pos2::new(left, rect.center().y - glyph / 2.0), Vec2::splat(glyph));
    // A struck glyph gets its diagonal stroke
    let shade = if spec.struck {
        ink.gamma_multiply(STRUCK_OPACITY)
    } else {
        ink
    };
    spec.icon.image(glyph).tint(shade).paint_at(ui, at);
    // A source that is off is struck through
    if spec.struck {
        paint_strike(ui, at.center(), shade);
    }
    words.into_iter().for_each(|galley| {
        let origin = Pos2::new(
            at.right() + CAPSULE_BUTTON.1,
            rect.center().y - galley.size().y / 2.0,
        );
        ui.painter().galley_with_override_text_color(origin, galley, ink);
    });
    ui.painter().rect_stroke(
        rect.expand(2.0),
        look::get_radius(),
        look.focus,
        StrokeKind::Outside,
    );
    a11y::annotate(ui.ctx(), &response, spec.id);
    response.on_hover_text(spec.label)
}

/// A rounded bar floating over the content, centred horizontally on `anchor`'s x with its top at `anchor`'s y and
/// rows wrapping at `max_width`; returns its rectangle.
pub fn floating_bar(
    ui: &mut Ui,
    theme: &Theme,
    id: &str,
    anchor: Pos2,
    max_width: f32,
    mut add_contents: impl FnMut(&mut Ui),
) -> Rect {
    let area = Rect::from_min_size(anchor, Vec2::new(max_width, ui.max_rect().height()));
    // 1. A hidden pass measures the bar, so the first drawn frame already sits centred (a click may land on it at once)
    let mut measure = ui.new_child(
        UiBuilder::new()
            .id_salt(("floating-bar-measure", id))
            .max_rect(area)
            .sizing_pass()
            .invisible(),
    );
    let size = capsule_frame(theme)
        .show(&mut measure, &mut add_contents)
        .response
        .rect
        .size();
    let left = anchor.x - size.x / 2.0;
    let area = Rect::from_min_size(Pos2::new(left, anchor.y), area.size());
    // 2. The bar takes every press on it. Its buttons only sense clicks, so egui would give the drag of the same press to the
    //    canvas below, which then draws a shape behind the bar
    ui.interact(
        Rect::from_min_size(area.min, size),
        ui.make_persistent_id(("floating-bar", id)),
        Sense::click_and_drag(),
    );
    // 3. The visible pass, inside the parent's layer after the content below it, so the bar wins the pointer
    ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
        capsule_frame(theme).show(ui, &mut add_contents).response.rect
    })
    .inner
}
