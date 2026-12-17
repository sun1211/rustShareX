//! Shared drawing helpers of the image-tool windows. Every helper is one widget; what to show is decided in the models
//! (convention §8). Actions come back through `out` so a frame applies them after drawing.

use egui::{Color32, RichText, TextureHandle, Ui, Vec2, accesskit};
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::theme::generated::{H_MD, H_SM, RADIUS_SM};
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, ColorInputSpec, IconButtonSpec, SegmentSpec, SelectOption, SelectSpec,
    TextAreaSpec, TextFieldSpec, TextKind, ToggleKind, button, button_wide, color_input_lower, hint_label,
    icon_button_sized, measure_button_ex, segmented_choice, select, text_area, text_field, text_field_mono,
    toggle,
};

/// The theme and the translations a window is drawn with.
pub struct Look<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
}

/// A text node with a stable id that tests and the accessibility tree can read.
pub fn render_text(ui: &mut Ui, look: &Look<'_>, id: &str, text: &str) {
    let color = look.theme.palette().text;
    let label = ui.label(RichText::new(text).color(color));
    a11y::annotate(ui.ctx(), &label, id);
    a11y::set_label(ui.ctx(), &label, text);
}

/// A failure line in the error colour.
pub fn render_error(ui: &mut Ui, look: &Look<'_>, id: &str, text: &str) {
    let label = ui.label(RichText::new(text).color(look.theme.palette().error));
    a11y::annotate(ui.ctx(), &label, id);
    a11y::set_label(ui.ctx(), &label, text);
}

/// A push button that reports `action` when clicked.
pub fn render_button<A>(
    ui: &mut Ui,
    look: &Look<'_>,
    out: &mut Vec<A>,
    (id, key): (&str, &str),
    action: A,
    enabled: bool,
) {
    let label = look.i18n.tr(key);
    // A click reports the action
    if button(ui, look.theme, id, &label, ButtonVariant::Default, false, enabled).clicked() {
        out.push(action);
    }
}

/// A button drawn with the accent fill (the primary or highlighted one).
pub fn render_primary<A>(
    ui: &mut Ui,
    look: &Look<'_>,
    out: &mut Vec<A>,
    (id, key): (&str, &str),
    action: A,
    enabled: bool,
) {
    let label = look.i18n.tr(key);
    // A click reports the action
    if button(ui, look.theme, id, &label, ButtonVariant::Default, true, enabled).clicked() {
        out.push(action);
    }
}

/// A switch row that reports the new value through `make`.
pub fn render_switch<A>(
    ui: &mut Ui,
    look: &Look<'_>,
    out: &mut Vec<A>,
    (id, key): (&str, &str),
    value: bool,
    make: impl Fn(bool) -> A,
) {
    let label = look.i18n.tr(key);
    let mut on = value;
    // A flip reports the new value
    if toggle(ui, look.theme, id, &label, &mut on, ToggleKind::Switch, true).changed() {
        out.push(make(on));
    }
}

/// What a select box shows.
pub struct Choice<'a> {
    /// Stable id.
    pub id: &'a str,
    /// Accessible name.
    pub label: &'a str,
    /// The entries.
    pub options: &'a [String],
    /// The chosen entry.
    pub selected: Option<usize>,
    /// Shown while nothing is chosen.
    pub placeholder: &'a str,
    /// Whether it can be changed.
    pub enabled: bool,
    /// Outer width.
    pub width: f32,
}

/// A select box that reports the chosen index through `make`.
pub fn render_select<A>(
    ui: &mut Ui,
    look: &Look<'_>,
    out: &mut Vec<A>,
    choice: &Choice<'_>,
    make: impl Fn(usize) -> A,
) {
    let options: Vec<SelectOption<'_>> = choice
        .options
        .iter()
        .map(|l| SelectOption {
            label: l,
            enabled: true,
        })
        .collect();
    let spec = SelectSpec {
        id: choice.id,
        label: choice.label,
        options: &options,
        placeholder: choice.placeholder,
        enabled: choice.enabled,
        width: choice.width,
    };
    let mut selected = choice.selected;
    // A new choice is reported by its index
    if select(ui, look.theme, &spec, &mut selected).changed() {
        out.extend(selected.map(make));
    }
}

/// What a text field shows.
pub struct Field<'a> {
    /// Stable id.
    pub id: &'a str,
    /// Accessible name.
    pub label: &'a str,
    /// Placeholder.
    pub hint: &'a str,
    /// Single line or password.
    pub kind: TextKind,
    /// Whether it can be edited.
    pub enabled: bool,
    /// Outer width.
    pub width: f32,
}

/// A text field that reports the edited text through `make`.
pub fn render_field<A>(
    ui: &mut Ui,
    look: &Look<'_>,
    out: &mut Vec<A>,
    field: &Field<'_>,
    value: &str,
    make: impl Fn(String) -> A,
) {
    let spec = TextFieldSpec {
        id: field.id,
        label: field.label,
        hint: field.hint,
        kind: field.kind,
        invalid: false,
        enabled: field.enabled,
        width: field.width,
    };
    let mut text = value.to_owned();
    // An edit is reported with the new text
    if text_field(ui, look.theme, &spec, &mut text).changed() {
        out.push(make(text));
    }
}

/// A multi-line text box over `text`.
pub fn render_area(
    ui: &mut Ui,
    look: &Look<'_>,
    field: &Field<'_>,
    rows: usize,
    read_only: bool,
    text: &mut String,
) {
    let spec = TextAreaSpec {
        id: field.id,
        label: field.label,
        hint: field.hint,
        rows,
        read_only,
        mono: false,
        enabled: field.enabled,
        width: field.width,
    };
    text_area(ui, look.theme, &spec, text);
}

/// A picture preview (or an empty frame of the same size) with a stable id.
pub fn render_picture(ui: &mut Ui, id: &str, label: &str, texture: Option<&TextureHandle>, size: Vec2) {
    // A loaded texture is drawn; without one the space is reserved
    let response = match texture {
        Some(texture) => ui.add(
            egui::Image::new(texture)
                .max_size(size)
                .sense(egui::Sense::hover()),
        ),
        None => ui.allocate_response(size, egui::Sense::hover()),
    };
    a11y::annotate(ui.ctx(), &response, id);
    a11y::set_label(ui.ctx(), &response, label);
}

/// Uploads a picture as a texture; `None` when the bytes are not a picture.
pub fn upload(ctx: &egui::Context, name: &str, bytes: &[u8]) -> Option<TextureHandle> {
    let image = sx_codecs::decode_image(bytes, true).ok()?;
    let size = [image.width() as usize, image.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, image.data());
    Some(ctx.load_texture(name, color, egui::TextureOptions::LINEAR))
}

/// A check box that reports the new value through `make`.
pub fn render_check<A>(
    ui: &mut Ui,
    look: &Look<'_>,
    out: &mut Vec<A>,
    (id, key): (&str, &str),
    value: bool,
    make: impl Fn(bool) -> A,
) {
    let label = look.i18n.tr(key);
    render_check_text(ui, look, out, (id, &label), value, make);
}

/// [`render_check`] with its words already chosen.
pub fn render_check_text<A>(
    ui: &mut Ui,
    look: &Look<'_>,
    out: &mut Vec<A>,
    (id, label): (&str, &str),
    value: bool,
    make: impl Fn(bool) -> A,
) {
    let mut on = value;
    // A flip reports the new value
    if toggle(ui, look.theme, id, label, &mut on, ToggleKind::Checkbox, true).changed() {
        out.push(make(on));
    }
}

/// A slider that reports the moved value through `make`.
pub fn render_slider<A>(
    ui: &mut Ui,
    look: &Look<'_>,
    out: &mut Vec<A>,
    (id, key): (&str, &str),
    range: (f64, f64),
    value: f64,
    make: impl Fn(f64) -> A,
) {
    let label = look.i18n.tr(key);
    let spec = sx_ui_kit::widgets::SliderSpec {
        id,
        label: &label,
        min: range.0,
        max: range.1,
        step: 1.0,
        suffix: "",
        show_value: true,
        enabled: true,
        // As wide as the column it sits in, the value included
        width: ui.available_width(),
    };
    let mut moved = value;
    // A move reports the new value
    if sx_ui_kit::widgets::slider_row(ui, look.theme, &spec, &mut moved).changed() {
        out.push(make(moved));
    }
}

/// The line height of a radio row.
const RADIO_LINE: f32 = 18.0;

/// A radio group whose option ids are `<id>-<name>`; reports the picked index through `make`.
pub fn render_radio<A>(
    ui: &mut Ui,
    look: &Look<'_>,
    out: &mut Vec<A>,
    (id, key): (&str, &str),
    options: &[(String, String)],
    value: usize,
    make: impl Fn(usize) -> A,
) {
    let label = look.i18n.tr(key);
    let list: Vec<sx_ui_kit::widgets::RadioOption<'_>> = options
        .iter()
        .map(|(oid, text)| sx_ui_kit::widgets::RadioOption {
            id: oid,
            label: text,
            enabled: true,
        })
        .collect();
    let mut selected = value;
    // Rows one line high, as `.radio` is
    let height = RADIO_LINE;
    // A pick reports the new index
    if sx_ui_kit::widgets::radio_group_sized(ui, look.theme, id, &label, &list, &mut selected, height) {
        out.push(make(selected));
    }
}

/// A medium label of the body size (`.lbl.medium`), beside the control it names.
pub fn render_strong(ui: &mut Ui, look: &Look<'_>, text: &str) {
    let font = sx_ui_kit::fonts::font(13.0, 500);
    let words = RichText::new(text).font(font).color(look.theme.palette().text);
    ui.label(words);
}

/// Secondary text of 12 px (`.small.muted`), wrapping, with a stable id. No words, no height (the old empty `div`).
pub fn render_muted(ui: &mut Ui, look: &Look<'_>, id: &str, text: &str) {
    let ink = look.theme.palette().text_secondary;
    let words = RichText::new(text).size(12.0).color(ink);
    render_line(ui, id, text, egui::Label::new(words).wrap());
}

/// A note under its row (`.hint`). No words, no node.
pub fn render_hint(ui: &mut Ui, look: &Look<'_>, id: &str, text: &str) {
    // Only rows that have something to explain get a note
    if text.is_empty() {
        return;
    }
    let note = hint_label(ui, look.theme, text);
    a11y::annotate(ui.ctx(), &note, id);
    a11y::set_label(ui.ctx(), &note, text);
}

/// Draws `label`, or nothing of no height when `text` is empty, and names the node.
fn render_line(ui: &mut Ui, id: &str, text: &str, label: egui::Label) {
    // An empty line keeps its node for the tests and takes no room
    let line = match text.is_empty() {
        true => ui.allocate_response(Vec2::new(ui.available_width(), 0.0), egui::Sense::hover()),
        false => ui.add(label),
    };
    a11y::annotate(ui.ctx(), &line, id);
    a11y::set_label(ui.ctx(), &line, text);
}

/// A secondary path line in the fixed-width font (`.mono.small.muted`), cut short when too long; no height without a path.
pub fn render_path(ui: &mut Ui, look: &Look<'_>, id: &str, text: &str) {
    let ink = look.theme.palette().text_secondary;
    let words = RichText::new(text).monospace().size(12.0).color(ink);
    // One line, cut with an ellipsis when too long
    render_line(ui, id, text, egui::Label::new(words).truncate());
}

/// What a push button with a glyph looks like.
#[derive(Clone, Copy, Debug)]
pub struct Push {
    /// The glyph before the words, when the old button has one.
    pub icon: Option<Icon>,
    /// The accent fill (`.btn.primary`).
    pub primary: bool,
    /// Whether it reacts.
    pub enabled: bool,
    /// The control height, or the small one (`.btn.sm`).
    pub small: bool,
    /// The width of its column, or 0 to hug its words.
    pub width: f32,
}

/// A button that reports `action` when clicked.
pub fn render_push<A>(
    ui: &mut Ui,
    look: &Look<'_>,
    out: &mut Vec<A>,
    (id, key): (&str, &str),
    push: Push,
    action: A,
) {
    let label = look.i18n.tr(key);
    let spec = get_push_spec(id, &label, push);
    // A click reports the action
    if button_wide(ui, look.theme, &spec, push.width).clicked() {
        out.push(action);
    }
}

/// How wide the button of `push` is when it hugs its words.
pub fn measure_push(ui: &Ui, look: &Look<'_>, (id, key): (&str, &str), push: Push) -> f32 {
    let label = look.i18n.tr(key);
    measure_button_ex(ui, &get_push_spec(id, &label, push))
}

/// The kit button of a [`Push`].
fn get_push_spec<'a>(id: &'a str, label: &'a str, push: Push) -> ButtonSpec<'a> {
    ButtonSpec {
        id,
        label,
        icon: push.icon,
        hint: None,
        variant: ButtonVariant::Default,
        active: push.primary,
        enabled: push.enabled,
        height: get_button_height(push.small),
    }
}

/// The height of a button.
fn get_button_height(small: bool) -> f32 {
    // `.btn.sm` is the only shorter one
    match small {
        true => H_SM,
        false => H_MD,
    }
}

/// A small ghost icon button that reports `action` when clicked.
pub fn render_icon_action<A>(
    ui: &mut Ui,
    look: &Look<'_>,
    out: &mut Vec<A>,
    (id, key): (&str, &str),
    (icon, enabled): (Icon, bool),
    action: A,
) {
    let label = look.i18n.tr(key);
    let spec = IconButtonSpec {
        id,
        icon,
        label: &label,
        shortcut: None,
        variant: ButtonVariant::Ghost,
        active: false,
        enabled,
    };
    // A click reports the action
    if icon_button_sized(ui, look.theme, &spec, H_SM).clicked() {
        out.push(action);
    }
}

/// A radio group drawn as the old segmented control; `options` are (id, words), `at` the picked one.
pub fn render_seg<A>(
    ui: &mut Ui,
    look: &Look<'_>,
    out: &mut Vec<A>,
    (id, label): (&str, &str),
    options: &[(String, String)],
    at: usize,
    make: impl Fn(usize) -> A,
) {
    let specs: Vec<SegmentSpec<'_>> = options
        .iter()
        .map(|(oid, words)| SegmentSpec {
            id: oid,
            label: words,
            icon: None,
            enabled: true,
        })
        .collect();
    let mut selected = at;
    // A pick reports the new index
    if segmented_choice(ui, look.theme, id, label, &specs, &mut selected) {
        out.push(make(selected));
    }
}

/// The drawing of a split grid (`.tool-split-grid`): 120×80, tiles 2 px apart.
const GRID: Vec2 = Vec2::new(120.0, 80.0);
const GRID_GAP: f32 = 2.0;
const GRID_RADIUS: f32 = 6.0;

/// Draws `columns` × `rows` tiles. Decoration only, as the old one is hidden from screen readers.
pub fn render_split_grid(ui: &mut Ui, look: &Look<'_>, (columns, rows): (usize, usize)) {
    let (rect, _) = ui.allocate_exact_size(GRID, egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, GRID_RADIUS, look.theme.accent.subtle_hover);
    // The gaps are lines of the card's own colour cut through the tiles
    let card = look.theme.palette().bg_card;
    // Down the tiles first
    for x in get_cuts(GRID.x, columns) {
        let cut = egui::Rect::from_min_size(rect.min + Vec2::new(x, 0.0), Vec2::new(GRID_GAP, GRID.y));
        painter.rect_filled(cut, 0.0, card);
    }
    // And the same across
    for y in get_cuts(GRID.y, rows) {
        let cut = egui::Rect::from_min_size(rect.min + Vec2::new(0.0, y), Vec2::new(GRID.x, GRID_GAP));
        painter.rect_filled(cut, 0.0, card);
    }
}

/// Where the gaps of `count` tiles over `length` start. More gaps than pixels draw none, so a huge grid stays a plain block.
fn get_cuts(length: f32, count: usize) -> Vec<f32> {
    let gaps = count.saturating_sub(1);
    let tile = (length - GRID_GAP * gaps as f32) / count.max(1) as f32;
    // No room for tiles, no cuts
    if tile <= 0.0 {
        return Vec::new();
    }
    (1..count)
        .map(|k| k as f32 * (tile + GRID_GAP) - GRID_GAP)
        .collect()
}

/// "Grid size:" and the size in bold beside the drawing; the node is the size alone.
pub fn render_grid_size(ui: &mut Ui, look: &Look<'_>, id: &str, (words, size): (&str, &str)) {
    let ink = look.theme.palette().text_secondary;
    let name = ui.label(RichText::new(words).color(ink));
    a11y::set_label(ui.ctx(), &name, words);
    // The space between the two is a word space, not a control gap
    ui.add_space(4.0 - ui.spacing().item_spacing.x);
    let bold = RichText::new(size)
        .font(sx_ui_kit::fonts::font(13.0, 700))
        .color(ink);
    let value = ui.label(bold);
    a11y::annotate(ui.ctx(), &value, id);
    a11y::set_label(ui.ctx(), &value, size);
}

/// The side of a position square and the gap between two (`.tool-position-grid`).
const CELL: f32 = 22.0;
const CELL_GAP: f32 = 4.0;

/// A 3×3 grid of squares as one radio group; the chosen square is filled with the accent. `cells` are node ids and names.
pub fn render_position_grid<A>(
    ui: &mut Ui,
    look: &Look<'_>,
    out: &mut Vec<A>,
    (id, label): (&str, &str),
    cells: &[(&str, &str); 9],
    at: usize,
    make: impl Fn(usize) -> A,
) {
    ui.vertical(|ui| {
        a11y::describe_ui(ui, accesskit::Role::RadioGroup, label, id);
        // Rows of three, no taller than their squares
        ui.spacing_mut().item_spacing = Vec2::splat(CELL_GAP);
        ui.spacing_mut().interact_size = Vec2::ZERO;
        // Three rows of three squares
        for (row, three) in cells.chunks(3).enumerate() {
            ui.horizontal(|ui| render_cells(ui, look, out, three, (row * 3, at), &make));
        }
    });
}

/// One row of the grid; `first` is the index of its left square.
fn render_cells<A>(
    ui: &mut Ui,
    look: &Look<'_>,
    out: &mut Vec<A>,
    three: &[(&str, &str)],
    (first, at): (usize, usize),
    make: &impl Fn(usize) -> A,
) {
    // Left to right
    for (i, cell) in three.iter().enumerate() {
        // A click picks the square under it
        if render_cell(ui, look, *cell, first + i == at) {
            out.push(make(first + i));
        }
    }
}

/// One square, a radio button named after its place; true when it was clicked.
fn render_cell(ui: &mut Ui, look: &Look<'_>, (id, name): (&str, &str), on: bool) -> bool {
    // The square: 22 px, 1 px border, small corners
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(CELL), egui::Sense::click());
    let (fill, border) = get_cell_colors(look, on);
    let radius = RADIUS_SM;
    let line = egui::Stroke::new(1.0, border);
    ui.painter()
        .rect(rect, radius, fill, line, egui::StrokeKind::Inside);
    // The keyboard focus is shown as on the other controls
    if response.has_focus() {
        paint_ring(ui, look, rect, radius);
    }
    // A screen reader hears a radio button with its place
    let info = || egui::WidgetInfo::selected(accesskit::Role::RadioButton, true, on, name);
    response.widget_info(info);
    a11y::annotate(ui.ctx(), &response, id);
    response.clicked()
}

/// The focus ring around a square.
fn paint_ring(ui: &Ui, look: &Look<'_>, rect: egui::Rect, radius: f32) {
    let ring = egui::Stroke::new(2.0, look.theme.accent.start);
    ui.painter()
        .rect_stroke(rect, radius, ring, egui::StrokeKind::Outside);
}

/// Fill and border of a square.
fn get_cell_colors(look: &Look<'_>, on: bool) -> (Color32, Color32) {
    let p = look.theme.palette();
    // The chosen one is accent all over
    if on {
        return (look.theme.accent.start, look.theme.accent.start);
    }
    (p.control_bg, p.control_border)
}

/// A number box with a unit, `width` wide, that reports the edited value through `make`.
pub fn render_unit_number<A>(
    ui: &mut Ui,
    look: &Look<'_>,
    out: &mut Vec<A>,
    (id, label): (&str, &str),
    (range, suffix, width): ((f64, f64), Option<&str>, f32),
    value: f64,
    make: impl Fn(f64) -> A,
) {
    let spec = sx_ui_kit::widgets::NumberFieldSpec {
        id,
        label,
        min: range.0,
        max: range.1,
        step: 1.0,
        enabled: true,
        width,
        suffix,
    };
    let mut edited = value;
    // An edit reports the new number
    if sx_ui_kit::widgets::number_field(ui, look.theme, &spec, &mut edited).changed() {
        out.push(make(edited));
    }
}

/// A fixed-width text field that reports the edited text through `make`.
pub fn render_mono_field<A>(
    ui: &mut Ui,
    look: &Look<'_>,
    out: &mut Vec<A>,
    field: &Field<'_>,
    value: &str,
    make: impl Fn(String) -> A,
) {
    let spec = TextFieldSpec {
        id: field.id,
        label: field.label,
        hint: field.hint,
        kind: field.kind,
        invalid: false,
        enabled: field.enabled,
        width: field.width,
    };
    let mut text = value.to_owned();
    // An edit is reported with the new text
    if text_field_mono(ui, look.theme, &spec, &mut text).changed() {
        out.push(make(text));
    }
}

/// A colour control (swatch, `#rrggbb`, chevron) over the colour `shown`; reports the picked colour as `#rrggbb` through `make`.
pub fn render_color<A>(
    ui: &mut Ui,
    look: &Look<'_>,
    out: &mut Vec<A>,
    (id, label): (&str, &str),
    shown: &str,
    make: impl Fn(String) -> A,
) {
    // The model holds the colour as text; the control edits it as a colour
    let mut color = Color32::from_hex(shown).unwrap_or(Color32::WHITE);
    let spec = ColorInputSpec {
        id,
        label,
        enabled: true,
    };
    // A new colour is reported in the model's form
    if color_input_lower(ui, look.theme, &spec, &mut color).changed() {
        out.push(make(get_hex(color)));
    }
}

/// `#rrggbb` of a picked colour.
fn get_hex(color: Color32) -> String {
    let [r, g, b, _] = color.to_array();
    format!("#{r:02x}{g:02x}{b:02x}")
}
