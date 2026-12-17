//! Input widgets: TextField, TextArea, NumberField, Select, AutoComplete, ColorInput and Slider. The look comes from
//! `look::get_field_look`; values and keys go through the pure helpers in `logic`.

use super::collections::{RowSpec, row};
use super::look::{self, FieldLook};
use super::{get_label_font, input, logic};
use crate::a11y;
use crate::icons::Icon;
use crate::theme::Theme;
use crate::theme::generated::{H_MD, ICON_MD, RADIUS_SM, SPACE_8};
use egui::{
    Align2, Color32, FontId, Id, InnerResponse, Margin, Popup, PopupCloseBehavior, Pos2, Rect, Response,
    RichText, Sense, SetOpenCommand, Stroke, StrokeKind, TextEdit, Ui, Vec2, WidgetInfo, accesskit,
};

/// The kind of a text field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextKind {
    /// One line.
    Single,
    /// One line, masked.
    Password,
    /// Several lines.
    Multiline,
}

/// A text field.
#[derive(Debug, Clone, Copy)]
pub struct TextFieldSpec<'a> {
    /// Stable `s-…` id.
    pub id: &'a str,
    /// Accessible name.
    pub label: &'a str,
    /// Placeholder shown while empty.
    pub hint: &'a str,
    /// Single, password or multiline.
    pub kind: TextKind,
    /// Draws the error border.
    pub invalid: bool,
    /// Whether it can be edited.
    pub enabled: bool,
    /// Outer width in points.
    pub width: f32,
}

/// Inner margin of a one-line field: 8 px at the sides, none above and below (`.input { padding: 0 10px }`, the edit is
/// centred in the 34 px frame).
const LINE_MARGIN: Margin = Margin::symmetric(8, 0);
/// Inner margin of a one-line field with a glyph in front: the design's `.input { padding: 0 10px }`.
const ICON_MARGIN: Margin = Margin::symmetric(10, 0);
/// Gap between the glyph of a field and its text (`.input { gap: 6px }`).
const ICON_GAP: f32 = 6.0;
/// Inner margin of a field that shows several lines (a text area, a multi-line text field).
const AREA_MARGIN: Margin = Margin::symmetric(10, 8);
/// Inner margin of a number field: no margin at the right, where its spinner column (`.num { padding-right: 0 }`) is.
const NUMBER_MARGIN: Margin = Margin {
    left: 8,
    right: 0,
    top: 0,
    bottom: 0,
};
/// Height of the edit of a one-line frame: the 34 px control height less the two 1 px borders of the frame.
const LINE_EDIT_H: f32 = H_MD - 2.0;
/// Width of the spinner column of a number field (`.num .spin { width: 22px }`).
const SPIN_W: f32 = 22.0;

/// The inner margin of a text field of `kind`.
fn get_field_margin(kind: TextKind) -> Margin {
    // A one-line field is centred in its 34 px frame, a multi-line one keeps its vertical padding
    match kind {
        TextKind::Single | TextKind::Password => LINE_MARGIN,
        TextKind::Multiline => AREA_MARGIN,
    }
}

/// The width of the edit inside a frame of `outer` width: the frame's inner margin and its two 1 px borders are part of the outer
/// width (`.input { width: 100% }`, `box-sizing: border-box`).
fn get_edit_width(outer: f32, margin: Margin) -> f32 {
    // The margin on both sides and the borders come off, whatever is left is the edit (never narrower than 20 px)
    (outer - f32::from(margin.left) - f32::from(margin.right) - 2.0).max(20.0)
}

/// Runs `add` in a scope that ignores input while `enabled` is false and keeps the colours of the surroundings: a disabled field of the
/// old windows is drawn at full strength (`.input.disabled`: the disabled fill and text colours, the usual border), not faded as
/// egui fades a disabled scope. A card that is itself faded stays faded.
fn add_inert_ui<R>(ui: &mut Ui, enabled: bool, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    // The opacity the surroundings have before the scope halves it
    let opacity = ui.opacity();
    ui.add_enabled_ui(enabled, |ui| {
        // Undo the halving; an enabled scope was not halved, so this changes nothing there
        ui.set_opacity(opacity);
        add(ui)
    })
}

/// Draws the field frame around `add` and colours it from the response's state.
fn framed(
    ui: &mut Ui,
    theme: &Theme,
    margin: Margin,
    enabled: bool,
    invalid: bool,
    add: impl FnOnce(&mut Ui) -> Response,
) -> Response {
    // A frame whose content has nothing more to hand back
    framed_with(ui, theme, margin, enabled, invalid, |ui| (add(ui), ())).0
}

/// [`framed`] around content that also hands back `R` (the spinner buttons of a number field).
fn framed_with<R>(
    ui: &mut Ui,
    theme: &Theme,
    margin: Margin,
    enabled: bool,
    invalid: bool,
    add: impl FnOnce(&mut Ui) -> (Response, R),
) -> (Response, R) {
    // The border is part of the frame from the start (only its colour is known later): a frame that gets its width
    // after the content was placed grows 1 px to the left and top of where it was allocated
    let mut prepared = egui::Frame::new()
        .inner_margin(margin)
        .corner_radius(RADIUS_SM)
        .stroke(Stroke::new(1.0, Color32::TRANSPARENT))
        .begin(ui);
    let (response, extra) = add(&mut prepared.content_ui);
    let look: FieldLook = look::get_field_look(theme, look::get_interaction(&response, enabled), invalid);
    // The frame is coloured after the content, when the focus state is known
    prepared.frame.fill = look.fill;
    prepared.frame.stroke = Stroke::new(1.0, look.border);
    let outer = prepared.end(ui);
    ui.painter()
        .rect_stroke(outer.rect.expand(2.0), RADIUS_SM, look.focus, StrokeKind::Outside);
    (response, extra)
}

/// Adds an edit to a field frame: the row is the 32 px between the borders and the text sits in its middle.
fn add_edit(ui: &mut Ui, edit: TextEdit<'_>) -> Response {
    // The theme's control height (34) would make the frame 36 high: the frame's two borders take 2 px of it
    ui.spacing_mut().interact_size.y = LINE_EDIT_H;
    ui.add(edit)
}

/// [`add_edit`] with a glyph in front of the edit: both sit on the middle line of the row, 6 px apart.
fn add_edit_with_icon(ui: &mut Ui, theme: &Theme, edit: TextEdit<'_>, icon: Option<Icon>) -> Response {
    // Without a glyph the edit is the row
    let Some(icon) = icon else {
        return add_edit(ui, edit);
    };
    ui.spacing_mut().interact_size.y = LINE_EDIT_H;
    ui.spacing_mut().item_spacing.x = ICON_GAP;
    // The glyph, then the edit, centred on the row
    ui.horizontal(|ui| {
        ui.add(icon.image(ICON_MD).tint(theme.palette().text_secondary));
        ui.add(edit)
    })
    .inner
}

/// The colour of the text typed in a field: the text colour, the disabled one while the field is disabled (`.input.disabled`).
fn get_ink(theme: &Theme, enabled: bool) -> Color32 {
    let p = theme.palette();
    // Only a disabled field changes its text colour
    if enabled { p.text } else { p.text_disabled }
}

/// The placeholder text style.
fn get_hint(theme: &Theme, hint: &str) -> RichText {
    RichText::new(hint).color(theme.palette().text_tertiary)
}

/// Draws a text field and returns the edit's response.
pub fn text_field(ui: &mut Ui, theme: &Theme, spec: &TextFieldSpec<'_>, text: &mut String) -> Response {
    // The plain field has no glyph in front of its text
    text_field_with(ui, theme, spec, (None, false), text)
}

/// Draws a one-line text field with a glyph in front of the text (`.input` holding an `.ic`, the search box of a window): the
/// frame is exactly `spec.width` wide and 34 px high.
pub fn text_field_icon(
    ui: &mut Ui,
    theme: &Theme,
    spec: &TextFieldSpec<'_>,
    icon: Icon,
    text: &mut String,
) -> Response {
    text_field_with(ui, theme, spec, (Some(icon), false), text)
}

/// Draws a one-line text field whose text is 12 px monospace (`.input.mono`): a file name, a path.
pub fn text_field_mono(ui: &mut Ui, theme: &Theme, spec: &TextFieldSpec<'_>, text: &mut String) -> Response {
    // The same field, only the font of its text differs
    text_field_with(ui, theme, spec, (None, true), text)
}

/// The frame of a [`key_box`]: 100 px wide (`.input.w-sm`) and 28 px high (`min-height: 28px`).
const KEY_BOX_SIZE: Vec2 = Vec2::new(100.0, 28.0);
/// The size of its text, a notch under the mono boxes' 12 px (old picture `s-set-02d`: the letter is about 8 px high).
const KEY_BOX_FONT: f32 = 11.0;

/// A read-only box in 12 px monospace that shows `text` (`placeholder` while it is empty) and takes the focus on a click, so that the caller
/// can record the next key press in it (`$TS toolbar-customization.tsx` hotkey box: `.input.w-sm.mono` with a read-only `<input>`).
pub fn key_box(
    ui: &mut Ui,
    theme: &Theme,
    (id, label): (&str, &str),
    (text, placeholder): (&str, &str),
    enabled: bool,
) -> Response {
    // The edit works on a copy: whatever is typed is dropped, so the box stays read-only
    let mut shown = text.to_owned();
    // The box is placed in a room of its own size: in a row that is taller (and centres its parts) a frame would take the row's whole height
    let inner = ui
        .allocate_ui(KEY_BOX_SIZE, |ui| {
            add_inert_ui(ui, enabled, |ui| {
                framed(ui, theme, LINE_MARGIN, enabled, false, |ui| {
                    // The frame's 28 px less its two borders is the edit's row
                    ui.spacing_mut().interact_size.y = KEY_BOX_SIZE.y - 2.0;
                    ui.add(
                        TextEdit::singleline(&mut shown)
                            .font(FontId::monospace(KEY_BOX_FONT))
                            .align(Align2::LEFT_CENTER)
                            .frame(egui::Frame::NONE)
                            .text_color(get_ink(theme, enabled))
                            .desired_width(get_edit_width(KEY_BOX_SIZE.x, LINE_MARGIN))
                            .hint_text(get_hint(theme, placeholder)),
                    )
                })
            })
        })
        .inner;
    publish_text(ui, &inner, id, label);
    inner.inner
}

/// The height of a [`value_box`] (`.input { min-height: 34px }`) and the size of its monospace text, as the old pictures show it.
const VALUE_H: f32 = 34.0;
/// The size of the text of a value box.
const VALUE_FONT: f32 = 11.0;

/// A read-only value in an inset box `width` wide (`.input.mono.ro`): the text can be selected and copied but not changed.
pub fn value_box(ui: &mut Ui, theme: &Theme, (id, label): (&str, &str), text: &str, width: f32) -> Response {
    // The edit works on a copy: whatever is typed is dropped, so the box stays read-only
    let mut shown = text.to_owned();
    let p = theme.palette();
    let inner = egui::Frame::new()
        .fill(p.bg_inset)
        .stroke(Stroke::new(1.0, p.control_border))
        .corner_radius(RADIUS_SM)
        .inner_margin(ICON_MARGIN)
        .show(ui, |ui| {
            // The frame's 34 px less its two borders is the edit's row
            ui.spacing_mut().interact_size.y = VALUE_H - 2.0;
            ui.add(
                TextEdit::singleline(&mut shown)
                    .font(FontId::monospace(VALUE_FONT))
                    .align(Align2::LEFT_CENTER)
                    .frame(egui::Frame::NONE)
                    .text_color(p.text)
                    .desired_width((width - 2.0 * 10.0 - 2.0).max(20.0)),
            )
        });
    publish_text(ui, &inner, id, label);
    inner.inner
}

/// A text field with or without a glyph in front of its text, in the proportional font or (`mono`) in 12 px monospace.
fn text_field_with(
    ui: &mut Ui,
    theme: &Theme,
    spec: &TextFieldSpec<'_>,
    (icon, mono): (Option<Icon>, bool),
    text: &mut String,
) -> Response {
    // A glyph needs the design's 10 px padding; without one the field keeps its margin
    let margin = icon.map_or_else(|| get_field_margin(spec.kind), |_| ICON_MARGIN);
    // A disabled field is drawn inside a disabled scope
    let inner = add_inert_ui(ui, spec.enabled, |ui| {
        framed(ui, theme, margin, spec.enabled, spec.invalid, |ui| {
            add_edit_with_icon(
                ui,
                theme,
                get_edit(theme, spec, (icon.is_some(), mono), text),
                icon,
            )
        })
    });
    publish_text(ui, &inner, spec.id, spec.label);
    inner.inner
}

/// The egui edit of a text field spec.
fn get_edit<'t>(
    theme: &Theme,
    spec: &TextFieldSpec<'_>,
    (has_icon, mono): (bool, bool),
    text: &'t mut String,
) -> TextEdit<'t> {
    // The edit is what is left of the outer width: a plain field leaves 16 px of margin, one with a glyph the two 10 px
    // paddings, the two borders, the glyph and the gap
    let width = if has_icon {
        (spec.width - 2.0 * 10.0 - 2.0 - ICON_MD - ICON_GAP).max(20.0)
    } else {
        get_edit_width(spec.width, get_field_margin(spec.kind))
    };
    // Multiline fields get a few rows, single-line ones are masked when asked and centre their text (`.input
    // { align-items: center }`)
    let edit = match spec.kind {
        TextKind::Multiline => TextEdit::multiline(text).desired_rows(3),
        TextKind::Single | TextKind::Password => TextEdit::singleline(text)
            .password(spec.kind == TextKind::Password)
            .align(Align2::LEFT_CENTER),
    };
    // A mono field keeps the edit's own font size out of it: 12 px monospace
    let edit = if mono {
        edit.font(FontId::monospace(MONO_BOX_SIZE))
    } else {
        edit
    };
    edit.frame(egui::Frame::NONE)
        .text_color(get_ink(theme, spec.enabled))
        .desired_width(width)
        .hint_text(get_field_hint(theme, spec.hint, mono))
}

/// The placeholder of a one-line field: in a mono box it is mono as well, as CSS inherits the box's font.
fn get_field_hint(theme: &Theme, hint: &str, mono: bool) -> RichText {
    // Only the mono box changes the face
    match mono {
        true => get_hint(theme, hint).monospace().size(MONO_BOX_SIZE),
        false => get_hint(theme, hint),
    }
}

/// Publishes the stable id and the accessible name of an edit.
fn publish_text(ui: &Ui, inner: &InnerResponse<Response>, id: &str, label: &str) {
    a11y::annotate(ui.ctx(), &inner.inner, id);
    a11y::set_label(ui.ctx(), &inner.inner, label);
}

/// A multi-line text area.
#[derive(Debug, Clone, Copy)]
pub struct TextAreaSpec<'a> {
    /// Stable `s-…` id.
    pub id: &'a str,
    /// Accessible name.
    pub label: &'a str,
    /// Placeholder shown while empty.
    pub hint: &'a str,
    /// Visible rows.
    pub rows: usize,
    /// Cannot be edited but can be selected and copied.
    pub read_only: bool,
    /// Monospace text (logs, JSON).
    pub mono: bool,
    /// Whether it is usable at all.
    pub enabled: bool,
    /// Outer width in points.
    pub width: f32,
}

/// The lowest a filling text area can be dragged to (`.textarea { min-height: 80px }`).
const AREA_LEAST: f32 = 80.0;
/// Side of the square at the frame's bottom-right corner that takes the resize drag (the browser's `resize` handle).
const AREA_GRIP: f32 = 12.0;
/// Draws the resize grip in the corner of `frame` in `ink` (the secondary text colour: dark on the light fill, light on the dark one, as the
/// browser draws it in the old pictures) and returns how far the pointer dragged it vertically this frame.
fn render_area_grip(ui: &mut Ui, id: egui::Id, frame: Rect, ink: Color32) -> f32 {
    // The strokes of the browser's handle, as offsets from the frame's corner: a long diagonal and a short one beside it
    let corner = frame.max;
    let strokes = [
        ([-9.5_f32, -3.5], [-3.5_f32, -9.5]),
        ([-5.5_f32, -3.5], [-3.5_f32, -5.5]),
    ];
    // Each stroke is one line segment, 1 px wide
    for (from, to) in strokes {
        ui.painter().line_segment(
            [
                corner + Vec2::new(from[0], from[1]),
                corner + Vec2::new(to[0], to[1]),
            ],
            Stroke::new(1.0, ink),
        );
    }
    // The square around the strokes takes the drag, and the pointer shows it can resize
    let rect = Rect::from_min_max(corner - Vec2::splat(AREA_GRIP), corner);
    let response = ui
        .interact(rect, id, Sense::drag())
        .on_hover_cursor(egui::CursorIcon::ResizeVertical);
    response.drag_delta().y
}

/// Draws a multi-line text area: `spec.rows` lines high at least, taller when the user drags its grip down.
pub fn text_area(ui: &mut Ui, theme: &Theme, spec: &TextAreaSpec<'_>, text: &mut String) -> Response {
    // How much taller than its rows the user made the area (a browser textarea keeps its size the same way)
    let grown_key = ui.make_persistent_id((spec.id, "area-grown"));
    let grown: f32 = ui.data_mut(|d| d.get_temp(grown_key)).unwrap_or(0.0);
    // Same frame as a text field; read-only areas stay selectable but not editable
    let inner = add_inert_ui(ui, spec.enabled, |ui| {
        framed(ui, theme, AREA_MARGIN, spec.enabled, false, |ui| {
            let font = get_area_font(spec.mono);
            let width = get_edit_width(spec.width, AREA_MARGIN);
            // The text sits on the 18 px body line, so the rows are as high as the design's
            let mut layouter = |ui: &Ui, buffer: &dyn egui::TextBuffer, wrap: f32| {
                layout_area_text(ui, buffer.as_str(), wrap, font.clone())
            };
            let edit = TextEdit::multiline(text)
                .frame(egui::Frame::NONE)
                .text_color(get_ink(theme, spec.enabled))
                .font(get_area_font(spec.mono))
                .layouter(&mut layouter)
                .desired_rows(1)
                .min_size(Vec2::new(width, get_rows_height(spec.rows) + grown))
                .desired_width(width)
                .interactive(!spec.read_only)
                .hint_text(get_hint(theme, spec.hint));
            ui.add(edit)
        })
    });
    // The grip in the frame's corner: a drag moves the bottom edge, never above the rows
    let dragged = render_area_grip(
        ui,
        grown_key.with("grip"),
        inner.response.rect,
        theme.palette().text_secondary,
    );
    ui.data_mut(|d| d.insert_temp(grown_key, (grown + dragged).max(0.0)));
    publish_text(ui, &inner, spec.id, spec.label);
    inner.inner
}

/// The height of the edit of a text area of `rows` rows: the rows' own, but never under what the 80 px minimum frame leaves
/// (`.textarea { min-height: 80px }`).
fn get_rows_height(rows: usize) -> f32 {
    (rows as f32 * AREA_LINE).max(get_area_room(AREA_LEAST, AREA_MARGIN))
}

/// The height the scrolling part of a text area has inside a frame of `frame` outer height: the frame less its two
/// borders and the vertical padding of `margin`.
fn get_area_room(frame: f32, margin: Margin) -> f32 {
    let padding = f32::from(margin.top) + f32::from(margin.bottom);
    (frame - 2.0 - padding).max(1.0)
}

/// Draws a multi-line text area whose frame is `height` high whatever its text is: the edit fills the frame and the text
/// scrolls inside it (`TextArea fillMinHeight`). `spec.rows` is not used.
pub fn text_area_filling(
    ui: &mut Ui,
    theme: &Theme,
    spec: &TextAreaSpec<'_>,
    height: f32,
    text: &mut String,
) -> Response {
    render_area_sized(ui, theme, spec, height, &FILLING_AREA, text)
}

/// What differs between the areas that take a height: the least they are high, the margin inside and the least their scrolling part is
/// (egui keeps a scroll area at 64 px unless told otherwise).
struct AreaLook {
    /// The least the frame is high.
    least: f32,
    /// The inner margin of the frame.
    margin: Margin,
    /// The least the scrolling part is high.
    scrolled: f32,
}

/// The area of [`text_area_filling`]: 80 px at least, 8 px above and below.
const FILLING_AREA: AreaLook = AreaLook {
    least: AREA_LEAST,
    margin: AREA_MARGIN,
    scrolled: 64.0,
};

/// The area of [`text_area_short`]: its two borders, 2 px above and below (a browser's own padding of a `<textarea>`) and one line at
/// least; 10 px at the sides.
const SHORT_AREA: AreaLook = AreaLook {
    least: 2.0 + 2.0 * 2.0 + AREA_LINE,
    margin: Margin::symmetric(10, 2),
    scrolled: 0.0,
};

/// A text area [`text_area_filling`] without the 80 px minimum, for a box of a row or two (`.input.tool-fill`, whose `min-height: 0`
/// takes the minimum away): `height` high, never under one line, with the browser's 2 px of padding above and below.
pub fn text_area_short(
    ui: &mut Ui,
    theme: &Theme,
    spec: &TextAreaSpec<'_>,
    height: f32,
    text: &mut String,
) -> Response {
    render_area_sized(ui, theme, spec, height, &SHORT_AREA, text)
}

/// The area both [`text_area_filling`] and [`text_area_short`] draw: a frame `height` high (never under what `look` allows).
fn render_area_sized(
    ui: &mut Ui,
    theme: &Theme,
    spec: &TextAreaSpec<'_>,
    height: f32,
    look: &AreaLook,
    text: &mut String,
) -> Response {
    let (least, margin) = (look.least, look.margin);
    // How much the user's drag of the grip changed the height, kept as in `text_area`
    let grown_key = ui.make_persistent_id((spec.id, "area-grown"));
    let grown: f32 = ui.data_mut(|d| d.get_temp(grown_key)).unwrap_or(0.0);
    let outer = (height + grown).max(least);
    let room = get_area_room(outer, margin);
    let width = get_edit_width(spec.width, margin);
    let inner = add_inert_ui(ui, spec.enabled, |ui| {
        framed(ui, theme, margin, spec.enabled, false, |ui| {
            // The scrolling part is exactly as high as the frame leaves room for; the edit is at least as big, so a click
            // anywhere in the frame lands in it
            egui::ScrollArea::vertical()
                .max_height(room)
                .min_scrolled_height(look.scrolled)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    // The edit is never higher than the room: a control's 34 px would overflow a short frame
                    ui.spacing_mut().interact_size.y = room.min(ui.spacing().interact_size.y);
                    ui.add(
                        TextEdit::multiline(text)
                            .frame(egui::Frame::NONE)
                            .text_color(get_ink(theme, spec.enabled))
                            .font(get_area_font(spec.mono))
                            .desired_rows(1)
                            .desired_width(width)
                            .min_size(Vec2::new(width, room))
                            .interactive(!spec.read_only)
                            .hint_text(get_hint(theme, spec.hint)),
                    )
                })
                .inner
        })
    });
    let ink = theme.palette().text_secondary;
    let dragged = render_area_grip(ui, grown_key.with("grip"), inner.response.rect, ink);
    // The next frame is as high as what was dragged to
    let kept = (grown + dragged).max(least - height);
    ui.data_mut(|d| d.insert_temp(grown_key, kept));
    publish_text(ui, &inner, spec.id, spec.label);
    inner.inner
}

/// The size of the text of a mono box (`.mono-box { font: 12px/18px var(--sx-font-mono) }`).
const MONO_BOX_SIZE: f32 = 12.0;
/// The line height of the text of a mono box.
const MONO_BOX_LINE: f32 = 18.0;
/// The inner margin of a mono box (`padding: 10px 12px`).
const MONO_BOX_MARGIN: Margin = Margin::symmetric(12, 10);

/// Draws the read-only text box of the output box and the error details (`.mono-box`): `size` is the outer width and height, the
/// text is 12/18 monospace in the secondary colour on the inset background, can be selected and copied, and scrolls inside the box.
pub fn mono_box(
    ui: &mut Ui,
    theme: &Theme,
    (id, label): (&str, &str),
    size: (f32, f32),
    text: &str,
) -> Response {
    render_mono_box(ui, theme, (id, label), size, (text, false))
}

/// A mono box of a log: as [`mono_box`], and the newest line (the end of the text) stays in view while lines arrive.
pub fn mono_log_box(
    ui: &mut Ui,
    theme: &Theme,
    (id, label): (&str, &str),
    size: (f32, f32),
    text: &str,
) -> Response {
    render_mono_box(ui, theme, (id, label), size, (text, true))
}

/// The mono box; `(text, stick)` is the shown text and whether the view follows its end.
fn render_mono_box(
    ui: &mut Ui,
    theme: &Theme,
    (id, label): (&str, &str),
    size: (f32, f32),
    (text, stick): (&str, bool),
) -> Response {
    let p = theme.palette();
    // The box: inset fill, 1 px border, 6 px corners, padding 10 px above and below, 12 px at the sides
    let frame = egui::Frame::new()
        .fill(p.bg_inset)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(RADIUS_SM)
        .inner_margin(MONO_BOX_MARGIN);
    // What the frame leaves for the text: the margin and the two borders come off the outer size
    let room = Vec2::new(
        (size.0 - f32::from(MONO_BOX_MARGIN.left) - f32::from(MONO_BOX_MARGIN.right) - 2.0).max(20.0),
        (size.1 - f32::from(MONO_BOX_MARGIN.top) - f32::from(MONO_BOX_MARGIN.bottom) - 2.0).max(1.0),
    );
    // The text keeps the line height of the design and the secondary colour whatever the edit does with it
    let mut layouter = |ui: &Ui, buffer: &dyn egui::TextBuffer, wrap_width: f32| {
        let format = egui::TextFormat {
            font_id: FontId::monospace(MONO_BOX_SIZE),
            color: p.text_secondary,
            line_height: Some(MONO_BOX_LINE),
            ..egui::TextFormat::default()
        };
        let mut job = egui::text::LayoutJob::single_section(buffer.as_str().to_owned(), format);
        job.wrap.max_width = wrap_width;
        // The galley comes from the shared font set
        ui.fonts_mut(|fonts| fonts.layout_job(job))
    };
    let inner = frame.show(ui, |ui| {
        ui.set_width(room.x);
        // The scrolling part is exactly as high as the box leaves room for; a click anywhere in it lands in the edit
        egui::ScrollArea::vertical()
            .max_height(room.y)
            .auto_shrink([false, false])
            .stick_to_bottom(stick)
            .show(ui, |ui| {
                // A shared `&str` is a read-only buffer: the text can be selected and copied but not changed
                let mut shown = text;
                ui.add(
                    TextEdit::multiline(&mut shown)
                        .frame(egui::Frame::NONE)
                        .layouter(&mut layouter)
                        .desired_rows(1)
                        .desired_width(room.x)
                        .min_size(room),
                )
            })
            .inner
    });
    a11y::annotate(ui.ctx(), &inner.inner, id);
    a11y::set_label(ui.ctx(), &inner.inner, label);
    inner.inner
}

/// The line height of the text of an area: the design's body line (`--sx-text-body-line`) that `.textarea` inherits.
const AREA_LINE: f32 = 18.0;

/// Lays out the text of an area in `font` on the body line, in the colour the edit's ui gives its text.
fn layout_area_text(ui: &Ui, text: &str, wrap_width: f32, font: FontId) -> std::sync::Arc<egui::Galley> {
    let format = egui::TextFormat {
        font_id: font,
        color: ui.visuals().text_color(),
        line_height: Some(AREA_LINE),
        ..egui::TextFormat::default()
    };
    let mut job = egui::text::LayoutJob::single_section(text.to_owned(), format);
    job.wrap.max_width = wrap_width;
    ui.fonts_mut(|fonts| fonts.layout_job(job))
}

/// The font of a text area.
fn get_area_font(mono: bool) -> FontId {
    // Logs and JSON read better in the code face
    if mono {
        FontId::monospace(12.0)
    } else {
        get_label_font()
    }
}

/// Reads the edit buffer kept across frames: the user's text while the field has focus, `shown` otherwise.
fn load_buffer(ui: &Ui, key: Id, focused: bool, shown: &str) -> String {
    // Unfocused fields always mirror the value
    if !focused {
        return shown.to_owned();
    }
    ui.data(|d| d.get_temp::<String>(key))
        .unwrap_or_else(|| shown.to_owned())
}

/// A number field with spinner buttons.
#[derive(Debug, Clone, Copy)]
pub struct NumberFieldSpec<'a> {
    /// Stable `s-…` id; the buttons are `<id>-up` and `<id>-down`.
    pub id: &'a str,
    /// Accessible name.
    pub label: &'a str,
    /// Lower bound.
    pub min: f64,
    /// Upper bound.
    pub max: f64,
    /// Step of the arrows and buttons.
    pub step: f64,
    /// Whether it can be edited.
    pub enabled: bool,
    /// Outer width in points.
    pub width: f32,
    /// The unit after the value ("px", "ms"), drawn inside the frame in the tertiary colour (`.num .suffix`).
    pub suffix: Option<&'a str>,
}

/// One half of the spinner column: half the 32 px between the frame's borders, with a 10 px chevron.
fn spin_button(ui: &mut Ui, theme: &Theme, id: &str, label: &str, icon: Icon, enabled: bool) -> Response {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(SPIN_W, LINE_EDIT_H / 2.0), look::get_sense(enabled));
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Button, enabled, label));
    let colors = look::get_row_look(theme, response.hovered(), false, enabled);
    // Hover fill and a small chevron (`.num .spin .ic { font-size: 10px }`)
    ui.painter().rect_filled(rect, 0.0, colors.fill);
    icon.image(10.0)
        .tint(colors.text)
        .paint_at(ui, Rect::from_center_size(rect.center(), Vec2::splat(10.0)));
    a11y::annotate(ui.ctx(), &response, id);
    response
}

/// The steps the arrow keys ask for: Up is `+1`, Down `-1`, only while the field is focused and enabled.
fn take_number_steps(ui: &Ui, active: bool) -> i32 {
    // Keys of an unfocused or disabled field are left alone
    if !active {
        return 0;
    }
    // `take_arrows` counts Down as forward, the spinner counts Up as forward
    -(input::take_arrows(ui) as i32)
}

/// Draws a number field. Returns the edit's response.
pub fn number_field(ui: &mut Ui, theme: &Theme, spec: &NumberFieldSpec<'_>, value: &mut f64) -> Response {
    // The typed text lives in temp memory while the field is focused
    let edit_id = ui.make_persistent_id(spec.id);
    let buffer_key = edit_id.with("buffer");
    let decimals = logic::decimals_for_step(spec.step);
    let shown = logic::format_field_number(*value, decimals);
    let focused = ui.memory(|m| m.has_focus(edit_id));
    let key_steps = take_number_steps(ui, is_keyboard_active(focused, spec.enabled));
    // A field that was being typed into keeps its text for the pass on which the focus leaves it, so the blur below commits
    // what was typed; egui can report that loss a pass after another widget took the focus
    let editing_key = buffer_key.with("editing");
    let was_editing = ui.data(|d| d.get_temp::<bool>(editing_key)).unwrap_or(false);
    let is_typing = focused || was_editing;
    let mut text = load_buffer(ui, buffer_key, is_typing, &shown);
    let (mut edit, up, down) = number_row(ui, theme, spec, edit_id, &mut text);
    let before = *value;
    // Leaving the field commits the typed text (junk keeps the old value)
    commit_on_blur(&edit, &text, value, spec);
    let steps = key_steps + i32::from(up.clicked()) - i32::from(down.clicked());
    // Arrows and buttons move the value by whole steps
    apply_steps(steps, value, &mut text, spec, decimals);
    // A commit on blur or a spinner step changed the value without a keystroke: the caller must hear of it
    if (*value - before).abs() > f64::EPSILON {
        edit.mark_changed();
    }
    // The edit's own focus (not `Response::has_focus`, which is false while the OS window is unfocused) decides
    // whether the typed text survives to the next frame
    let editing = ui.memory(|m| m.has_focus(edit_id));
    let next = get_buffer_to_keep(editing, &text, *value, decimals);
    ui.data_mut(|d| {
        d.insert_temp(buffer_key, next);
        d.insert_temp(editing_key, editing);
    });
    publish_number(ui, &edit, spec, *value);
    edit
}

/// Whether the arrow keys belong to the field: it is focused and enabled.
fn is_keyboard_active(focused: bool, enabled: bool) -> bool {
    focused && enabled
}

/// Draws the edit with its spinner column inside one frame; returns (edit, up, down).
fn number_row(
    ui: &mut Ui,
    theme: &Theme,
    spec: &NumberFieldSpec<'_>,
    edit_id: egui::Id,
    text: &mut String,
) -> (Response, Response, Response) {
    // The frame wraps the edit and the spinner column (`.num .spin` is inside the frame)
    add_inert_ui(ui, spec.enabled, |ui| {
        let (edit, (up, down)) = framed_with(ui, theme, NUMBER_MARGIN, spec.enabled, false, |ui| {
            // The row is the 32 px between the borders, not the theme's 34
            ui.spacing_mut().interact_size.y = LINE_EDIT_H;
            ui.horizontal(|ui| {
                // The edit and the column touch: the column has its own border
                ui.spacing_mut().item_spacing.x = 0.0;
                // The unit and its 8 px gaps take their room from the edit
                let unit = get_unit_galley(ui, theme, spec);
                let room = unit.as_ref().map_or(0.0, |g| g.size().x + 2.0 * UNIT_GAP);
                let field = TextEdit::singleline(text)
                    .id(edit_id)
                    .frame(egui::Frame::NONE)
                    .text_color(get_ink(theme, spec.enabled))
                    .align(Align2::LEFT_CENTER)
                    .desired_width((spec.width - 8.0 - SPIN_W - 2.0 - room).max(20.0));
                let edit = ui.add(field);
                render_unit(ui, unit);
                (edit, spin_pair(ui, theme, spec))
            })
            .inner
        });
        (edit, up, down)
    })
    .inner
}

/// The space between the value, the unit and the spin column (`.input { gap: 8px }`).
const UNIT_GAP: f32 = 8.0;
/// The size of the unit text (`.suffix { font-size: 12px }`).
const UNIT_SIZE: f32 = 12.0;

/// The laid-out unit of a number field: 12 px in the tertiary colour (dimmed while disabled); `None` without a unit.
fn get_unit_galley(
    ui: &Ui,
    theme: &Theme,
    spec: &NumberFieldSpec<'_>,
) -> Option<std::sync::Arc<egui::Galley>> {
    spec.suffix.map(|text| {
        let ink = look::get_dimmed(theme.palette().text_tertiary, spec.enabled);
        ui.painter()
            .layout_no_wrap(text.to_owned(), crate::fonts::font(UNIT_SIZE, 400), ink)
    })
}

/// Draws the unit between the edit and the spin column: `UNIT_GAP` before it and after it, on the row's middle line.
fn render_unit(ui: &mut Ui, unit: Option<std::sync::Arc<egui::Galley>>) {
    // Without a unit nothing is drawn and no room is left
    let Some(galley) = unit else {
        return;
    };
    ui.add_space(UNIT_GAP);
    let (rect, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
    ui.painter().galley(rect.min, galley, Color32::PLACEHOLDER);
    ui.add_space(UNIT_GAP);
}

/// Commits the typed text when the edit lost focus.
fn commit_on_blur(edit: &Response, text: &str, value: &mut f64, spec: &NumberFieldSpec<'_>) {
    // Only a blur commits; typing alone does not
    if edit.lost_focus() {
        *value = logic::commit_number(text, *value, spec.min, spec.max);
    }
}

/// Moves the value by `steps` and refreshes the text.
fn apply_steps(steps: i32, value: &mut f64, text: &mut String, spec: &NumberFieldSpec<'_>, decimals: usize) {
    // No step keeps both as they are
    if steps != 0 {
        *value = logic::step_number(*value, steps, spec.step, spec.min, spec.max);
        *text = logic::format_field_number(*value, decimals);
    }
}

/// The spinner column: the two buttons stacked, with the column's left border and the line between them
/// (`.num .spin { border-left: 1px }`, `.spin span + span { border-top: 1px }`).
fn spin_pair(ui: &mut Ui, theme: &Theme, spec: &NumberFieldSpec<'_>) -> (Response, Response) {
    // Stacked with no gap between them
    let up_id = format!("{}-up", spec.id);
    let down_id = format!("{}-down", spec.id);
    let line = Stroke::new(
        1.0,
        look::get_dimmed(theme.palette().control_border, spec.enabled),
    );
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let up = spin_button(ui, theme, &up_id, "Increase", Icon::ChevronUp, spec.enabled);
        let down = spin_button(ui, theme, &down_id, "Decrease", Icon::ChevronDown, spec.enabled);
        // The two lines are drawn over the buttons: left edge of the column, and where the buttons meet
        let painter = ui.painter();
        painter.vline(up.rect.left(), up.rect.top()..=down.rect.bottom(), line);
        painter.hline(up.rect.x_range(), up.rect.bottom(), line);
        (up, down)
    })
    .inner
}

/// The text of a value: empty for NaN and infinities.
fn format_value(value: f64, decimals: usize) -> String {
    // A value that is not a number shows as an empty field
    if value.is_finite() {
        logic::format_number(value, decimals)
    } else {
        String::new()
    }
}

/// The buffer to remember: the typed text while editing, the formatted value otherwise.
fn get_buffer_to_keep(editing: bool, text: &str, value: f64, decimals: usize) -> String {
    // While editing the user's own text stays
    if editing {
        text.to_owned()
    } else {
        logic::format_field_number(value, decimals)
    }
}

/// The value published for a number: none for NaN.
fn get_published_value(value: f64) -> Option<f64> {
    value.is_finite().then_some(value)
}

/// Publishes role, name, id, range and step of a number field.
fn publish_number(ui: &Ui, edit: &Response, spec: &NumberFieldSpec<'_>, value: f64) {
    // A number field is a spin button with a range and a step
    a11y::annotate(ui.ctx(), edit, spec.id);
    a11y::set_role(ui.ctx(), edit, accesskit::Role::SpinButton);
    a11y::set_label(ui.ctx(), edit, spec.label);
    a11y::set_range(ui.ctx(), edit, spec.min, spec.max, get_published_value(value));
    a11y::set_step(ui.ctx(), edit, spec.step);
}

/// One option of a select box.
#[derive(Debug, Clone, Copy)]
pub struct SelectOption<'a> {
    /// Visible text and accessible name.
    pub label: &'a str,
    /// Whether it can be picked.
    pub enabled: bool,
}

/// A select box.
#[derive(Debug, Clone, Copy)]
pub struct SelectSpec<'a> {
    /// Stable `s-…` id; options are `<id>-opt-<n>`.
    pub id: &'a str,
    /// Accessible name.
    pub label: &'a str,
    /// The options.
    pub options: &'a [SelectOption<'a>],
    /// Shown while nothing is selected.
    pub placeholder: &'a str,
    /// Whether it can be changed.
    pub enabled: bool,
    /// Outer width in points.
    pub width: f32,
}

/// The text a select shows for its selection.
fn get_select_text<'a>(spec: &SelectSpec<'a>, selected: Option<usize>) -> (&'a str, bool) {
    // A valid selection shows its label, anything else the placeholder
    match selected.and_then(|i| spec.options.get(i)) {
        Some(option) => (option.label, true),
        None => (spec.placeholder, false),
    }
}

/// The space from the select's edge to its text: the 1 px border and the 10 px padding (`.select { padding: 0 10px }`).
const SELECT_INSET: f32 = 11.0;
/// The size of the chevron (`.select > .ic:last-child { font-size: 14px }`).
const SELECT_CHEVRON: f32 = 14.0;
/// The gap between the text and the chevron (`.select { gap: 6px }`).
const SELECT_GAP: f32 = 6.0;

/// The text of a select laid out on one line, cut with "…" where it would run past `room` (`.select .val { text-overflow: ellipsis }`).
fn get_select_galley(ui: &Ui, text: &str, ink: Color32, room: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), get_label_font(), ink);
    // One row, as wide as the room; what does not fit is replaced by an ellipsis
    job.wrap = egui::text::TextWrapping {
        max_width: room,
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    ui.painter().layout_job(job)
}

/// Draws the closed select box.
fn select_button(ui: &mut Ui, theme: &Theme, spec: &SelectSpec<'_>, text: &str, has_value: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(spec.width, H_MD), look::get_sense(spec.enabled));
    let colors = look::get_field_look(theme, look::get_interaction(&response, spec.enabled), false);
    let ink = get_select_ink(&colors, has_value);
    // The room for the text: between the padding and the chevron's box, a gap before it
    let room = spec.width - 2.0 * SELECT_INSET - SELECT_CHEVRON - SELECT_GAP;
    let galley = get_select_galley(ui, text, ink, room);
    // Frame, text at the left, chevron at the right, focus ring
    let painter = ui.painter();
    painter.rect(
        rect,
        RADIUS_SM,
        colors.fill,
        Stroke::new(1.0, colors.border),
        StrokeKind::Inside,
    );
    painter.galley(
        Pos2::new(
            rect.left() + SELECT_INSET,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        ink,
    );
    painter.rect_stroke(rect.expand(2.0), RADIUS_SM, colors.focus, StrokeKind::Outside);
    let chevron = Rect::from_center_size(
        Pos2::new(
            rect.right() - SELECT_INSET - SELECT_CHEVRON / 2.0,
            rect.center().y,
        ),
        Vec2::splat(SELECT_CHEVRON),
    );
    Icon::ChevronDown
        .image(SELECT_CHEVRON)
        .tint(colors.hint)
        .paint_at(ui, chevron);
    response
}

/// The text colour of a select: the entered colour for a value, the hint colour for the placeholder.
fn get_select_ink(colors: &FieldLook, has_value: bool) -> Color32 {
    // The placeholder is dimmer than a chosen value
    if has_value { colors.text } else { colors.hint }
}

/// The enabled flags of the options.
fn get_option_flags(options: &[SelectOption<'_>]) -> Vec<bool> {
    options.iter().map(|o| o.enabled).collect()
}

/// ArrowDown/Up on a focused, closed select change the value.
fn take_select_move(ui: &Ui, active: bool, selected: Option<usize>, flags: &[bool]) -> Option<usize> {
    // Keys act only on a focused, closed select
    if !active {
        return selected;
    }
    let delta = input::take_arrows(ui);
    // No arrow press keeps the value
    if delta == 0 {
        return selected;
    }
    logic::step_enabled(selected, flags, delta)
}

/// Keeps an open popup above the modal it was opened in. A popup layer that was used before the dialog was closed
/// stays in egui's layer order below the dialog when the dialog is shown again, and egui then blocks every click on
/// it (the History settings' header select ignored its second pick).
fn keep_popup_on_top(ctx: &egui::Context, popup_id: egui::Id, open: bool) {
    // A closed popup has no layer to raise
    if !open {
        return;
    }
    // Moving the layer to the top puts it back above the dialog
    ctx.memory_mut(|m| {
        m.areas_mut()
            .move_to_top(egui::LayerId::new(egui::Order::Foreground, popup_id));
    });
}

/// Draws a select box; returns the response of the closed box.
pub fn select(ui: &mut Ui, theme: &Theme, spec: &SelectSpec<'_>, selected: &mut Option<usize>) -> Response {
    // The closed box shows the selected label or the placeholder
    let (text, has_value) = get_select_text(spec, *selected);
    let mut response = select_button(ui, theme, spec, text, has_value);
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::ComboBox, spec.enabled, spec.label));
    let before = *selected;
    let popup_id = Popup::default_response_id(&response);
    let open = Popup::is_id_open(ui.ctx(), popup_id);
    keep_popup_on_top(ui.ctx(), popup_id, open);
    let flags = get_option_flags(spec.options);
    // Arrows change the value only while the box is focused and closed
    let active = is_select_keyboard_active(response.has_focus(), spec.enabled, open);
    *selected = take_select_move(ui, active, *selected, &flags);
    let picked = Popup::menu(&response)
        .width(spec.width)
        .show(|ui| select_options(ui, theme, spec, *selected))
        .and_then(|r| r.inner);
    // A click on an enabled option selects it (the popup closes itself)
    *selected = picked.or(*selected);
    // Callers read `changed()` for a new choice, so report it
    if *selected != before {
        response.mark_changed();
    }
    a11y::annotate(ui.ctx(), &response, spec.id);
    a11y::set_expanded(ui.ctx(), &response, open);
    a11y::set_value(ui.ctx(), &response, text);
    response
}

/// Whether the arrow keys change the select: focused, enabled and closed.
fn is_select_keyboard_active(focused: bool, enabled: bool, open: bool) -> bool {
    focused && enabled && !open
}

/// Draws the options of a select popup; returns the clicked index.
fn select_options(
    ui: &mut Ui,
    theme: &Theme,
    spec: &SelectSpec<'_>,
    selected: Option<usize>,
) -> Option<usize> {
    // Each option gets a stable `<id>-opt-<n>` id
    let ids: Vec<String> = (0..spec.options.len())
        .map(|i| format!("{}-opt-{i}", spec.id))
        .collect();
    // UI policy: a popup is never taller than the window; more options than fit scroll inside it (the same cap the main
    // window's menus get). The room is the window's, so the popup has its final height on its first frame.
    let max_height = ui.ctx().content_rect().height() - 2.0 * SPACE_8;
    ui.set_max_height(max_height);
    egui::ScrollArea::vertical()
        .max_height(max_height)
        .show(ui, |ui| {
            spec.options
                .iter()
                .enumerate()
                .map(|(i, o)| {
                    let mut row_spec = RowSpec::new(&ids[i], o.label, accesskit::Role::ListBoxOption);
                    row_spec.selected = selected == Some(i);
                    row_spec.enabled = o.enabled;
                    row(ui, theme, &row_spec)
                })
                .collect::<Vec<_>>()
                .iter()
                .position(Response::clicked)
        })
        .inner
}

/// An edit box with a suggestion list.
#[derive(Debug, Clone, Copy)]
pub struct AutoCompleteSpec<'a> {
    /// Stable `s-…` id; suggestions are `<id>-opt-<n>`.
    pub id: &'a str,
    /// Accessible name.
    pub label: &'a str,
    /// Placeholder shown while empty.
    pub hint: &'a str,
    /// All candidate values.
    pub options: &'a [String],
    /// Maximum suggestions shown.
    pub limit: usize,
    /// Whether it can be edited.
    pub enabled: bool,
    /// Outer width in points.
    pub width: f32,
}

/// Draws an autocomplete field; picking a suggestion writes it into `text`.
pub fn autocomplete(ui: &mut Ui, theme: &Theme, spec: &AutoCompleteSpec<'_>, text: &mut String) -> Response {
    // The plain field has no glyph in front of its text
    autocomplete_with(ui, theme, spec, None, text)
}

/// [`autocomplete`] with a glyph in front of the text (the search box of a window).
pub fn autocomplete_icon(
    ui: &mut Ui,
    theme: &Theme,
    spec: &AutoCompleteSpec<'_>,
    icon: Icon,
    text: &mut String,
) -> Response {
    autocomplete_with(ui, theme, spec, Some(icon), text)
}

/// An autocomplete field with or without a glyph in front of its text.
fn autocomplete_with(
    ui: &mut Ui,
    theme: &Theme,
    spec: &AutoCompleteSpec<'_>,
    icon: Option<Icon>,
    text: &mut String,
) -> Response {
    let field = TextFieldSpec {
        id: spec.id,
        label: spec.label,
        hint: spec.hint,
        kind: TextKind::Single,
        invalid: false,
        enabled: spec.enabled,
        width: spec.width,
    };
    let response = text_field_with(ui, theme, &field, (icon, false), text);
    a11y::set_role(ui.ctx(), &response, accesskit::Role::ComboBox);
    let suggestions = logic::filter_suggestions(spec.options, text, spec.limit);
    // Typing opens the list; with nothing to suggest it stays shut
    let open_command = get_open_command(response.changed(), !suggestions.is_empty());
    let picked = Popup::from_response(&response)
        .open_memory(open_command)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .width(spec.width)
        .show(|ui| suggestion_rows(ui, theme, spec, &suggestions))
        .and_then(|r| r.inner);
    // A picked suggestion replaces the text and closes the list
    apply_suggestion(ui, &response, text, spec.options, picked);
    response
}

/// Copies the picked suggestion into `text` and closes the list.
fn apply_suggestion(
    ui: &Ui,
    response: &Response,
    text: &mut String,
    options: &[String],
    picked: Option<usize>,
) {
    // Only a click on a row picks; a valid index is guaranteed by the filter
    if let Some(option) = picked.and_then(|i| options.get(i)) {
        take_suggestion(ui, response, text, option);
    }
}

/// Copies a suggestion into `text` and closes the list.
fn take_suggestion(ui: &Ui, response: &Response, text: &mut String, option: &str) {
    text.clear();
    text.push_str(option);
    Popup::close_id(ui.ctx(), Popup::default_response_id(response));
}

/// How the suggestion list changes this frame.
fn get_open_command(changed: bool, has_suggestions: bool) -> Option<SetOpenCommand> {
    // Typing opens (or closes, when nothing matches); otherwise the list keeps its state
    changed.then_some(SetOpenCommand::Bool(has_suggestions))
}

/// Draws the suggestions; returns the option index of the clicked one.
fn suggestion_rows(
    ui: &mut Ui,
    theme: &Theme,
    spec: &AutoCompleteSpec<'_>,
    suggestions: &[usize],
) -> Option<usize> {
    // Suggestions get the same `<id>-opt-<n>` ids as select options
    let ids: Vec<String> = (0..suggestions.len())
        .map(|k| format!("{}-opt-{k}", spec.id))
        .collect();
    suggestions
        .iter()
        .enumerate()
        .map(|(k, &i)| {
            let label = spec.options.get(i).map_or("", String::as_str);
            let row_spec = RowSpec::new(&ids[k], label, accesskit::Role::ListBoxOption);
            (i, row(ui, theme, &row_spec))
        })
        .collect::<Vec<_>>()
        .iter()
        .find(|(_, r)| r.clicked())
        .map(|(i, _)| *i)
}

/// A hex colour input.
#[derive(Debug, Clone, Copy)]
pub struct ColorInputSpec<'a> {
    /// Stable `s-…` id.
    pub id: &'a str,
    /// Accessible name.
    pub label: &'a str,
    /// Whether it can be edited.
    pub enabled: bool,
}

/// Padding of the picker frame: the 1 px border and the 6 px at the left, the 8 px at the right (`.picker { padding: 0 8px 0 6px }`).
const PICKER_PAD: (f32, f32) = (7.0, 9.0);
/// The side of the swatch (`.swatch { width: 22px; height: 22px }`) and its corner radius.
const SWATCH_SIDE: f32 = 22.0;
/// The gap between the swatch, the hex and the chevron (`.picker { gap: 8px }`).
const PICKER_GAP: f32 = 8.0;
/// The size of the chevron (`.picker > .ic:last-child { font-size: 12px }`).
const PICKER_CHEVRON: f32 = 12.0;

/// The width of the picker that shows its swatch and chevron only.
const PICKER_COMPACT_W: f32 = PICKER_PAD.0 + SWATCH_SIDE + PICKER_GAP + PICKER_CHEVRON + PICKER_PAD.1;

/// The size of the picker frame around a hex text of `text_w` points.
fn get_picker_width(text_w: f32) -> f32 {
    PICKER_PAD.0 + SWATCH_SIDE + PICKER_GAP + text_w + PICKER_GAP + PICKER_CHEVRON + PICKER_PAD.1
}

/// Paints the closed picker: the frame, the swatch, the hex and the chevron (`.picker`, hover `control-hover`).
fn render_picker(
    ui: &Ui,
    theme: &Theme,
    rect: Rect,
    response: &Response,
    (color, hex): (Color32, Option<&str>),
) {
    let p = theme.palette();
    let look = look::get_field_look(theme, look::get_interaction(response, true), false);
    // The frame is the control fill, one step lighter under the pointer
    let fill = if response.hovered() {
        p.control_hover
    } else {
        look.fill
    };
    let painter = ui.painter();
    painter.rect(
        rect,
        RADIUS_SM,
        fill,
        Stroke::new(1.0, look.border),
        StrokeKind::Inside,
    );
    painter.rect_stroke(rect.expand(2.0), RADIUS_SM, look.focus, StrokeKind::Outside);
    // The swatch: 22 px, 6 px inside the border, with the hover border colour around it
    let swatch = Rect::from_min_size(
        Pos2::new(rect.left() + PICKER_PAD.0, rect.center().y - SWATCH_SIDE / 2.0),
        Vec2::splat(SWATCH_SIDE),
    );
    painter.rect(
        swatch,
        5.0,
        color,
        Stroke::new(1.0, p.control_border_hover),
        StrokeKind::Inside,
    );
    // The hex after the swatch, when the picker shows one
    hex.iter()
        .for_each(|hex| render_picker_hex(ui, theme, rect, swatch.right(), hex));
    // The chevron ends 8 px before the border
    let chevron = Rect::from_center_size(
        Pos2::new(
            rect.right() - PICKER_PAD.1 - PICKER_CHEVRON / 2.0,
            rect.center().y,
        ),
        Vec2::splat(PICKER_CHEVRON),
    );
    Icon::ChevronDown
        .image(PICKER_CHEVRON)
        .tint(p.text_tertiary)
        .paint_at(ui, chevron);
}

/// The hex after the swatch, 13 px / 500, centred on the row.
fn render_picker_hex(ui: &Ui, theme: &Theme, rect: Rect, swatch_right: f32, hex: &str) {
    let p = theme.palette();
    let painter = ui.painter();
    // The hex text stands after the swatch, centred on the box
    let galley = painter.layout_no_wrap(hex.to_owned(), crate::fonts::font(13.0, 500), p.text);
    let at = Pos2::new(swatch_right + PICKER_GAP, rect.center().y - galley.size().y / 2.0);
    painter.galley(at, galley, p.text);
}

/// The popup of a picker: a hex edit. Valid hex text updates `color`, invalid text keeps it.
fn show_picker_popup(ui: &mut Ui, theme: &Theme, spec: &ColorInputSpec<'_>, color: &mut Color32) {
    // The typed hex lives in temp memory while focused so half-typed text survives
    let hex_id = format!("{}-hex", spec.id);
    let edit_id = ui.make_persistent_id(&hex_id);
    let buffer_key = edit_id.with("buffer");
    let focused = ui.memory(|m| m.has_focus(edit_id));
    let mut text = load_buffer(ui, buffer_key, focused, &logic::format_hex_color(*color));
    // The hex edit (no colour square: the old control opens the OS colour panel, which the kit cannot reach)
    let edit = framed(ui, theme, LINE_MARGIN, true, false, |ui| {
        add_edit(
            ui,
            TextEdit::singleline(&mut text)
                .id(edit_id)
                .frame(egui::Frame::NONE)
                .text_color(get_ink(theme, true))
                .align(Align2::LEFT_CENTER)
                .desired_width(84.0),
        )
    });
    // Only text that parses as a colour changes it
    if let Some(parsed) = logic::parse_hex_color(&text) {
        *color = parsed;
    }
    // Memory focus, not `has_focus`: the latter is false while the OS window is unfocused and would drop the text
    let editing = ui.memory(|m| m.has_focus(edit_id));
    let keep = get_color_buffer(editing, &text, *color);
    ui.data_mut(|d| d.insert_temp(buffer_key, keep));
    // The edit is a named text input with its own id
    a11y::annotate(ui.ctx(), &edit, &hex_id);
    a11y::set_label(ui.ctx(), &edit, spec.label);
}

/// Draws the colour picker of the old windows (`.picker`: swatch, hex, chevron); a click opens the popup with the hex edit. Valid hex text updates `color`, invalid text keeps it. `changed()` reports a new colour.
pub fn color_input(ui: &mut Ui, theme: &Theme, spec: &ColorInputSpec<'_>, color: &mut Color32) -> Response {
    let hex = logic::format_hex_color(*color);
    render_hex_input(ui, theme, spec, color, hex)
}

/// [`color_input`] with its hex in lower case, as the tool windows that format the value themselves show it.
pub fn color_input_lower(
    ui: &mut Ui,
    theme: &Theme,
    spec: &ColorInputSpec<'_>,
    color: &mut Color32,
) -> Response {
    render_hex_input(
        ui,
        theme,
        spec,
        color,
        logic::format_hex_color(*color).to_lowercase(),
    )
}

/// The picker as wide as its shown hex text needs.
fn render_hex_input(
    ui: &mut Ui,
    theme: &Theme,
    spec: &ColorInputSpec<'_>,
    color: &mut Color32,
    hex: String,
) -> Response {
    // The frame is as wide as its hex text needs
    let galley =
        ui.painter()
            .layout_no_wrap(hex.clone(), crate::fonts::font(13.0, 500), theme.palette().text);
    let shown = (get_picker_width(galley.size().x), Some(hex.as_str()));
    color_picker_sized(ui, theme, spec, color, shown)
}

/// [`color_input`] without the hex text: the swatch and the chevron only (the New Image dialog, the editor's option bar).
pub fn color_swatch_input(
    ui: &mut Ui,
    theme: &Theme,
    spec: &ColorInputSpec<'_>,
    color: &mut Color32,
) -> Response {
    color_picker_sized(ui, theme, spec, color, (PICKER_COMPACT_W, None))
}

/// The picker `width` wide, showing `hex` when given.
fn color_picker_sized(
    ui: &mut Ui,
    theme: &Theme,
    spec: &ColorInputSpec<'_>,
    color: &mut Color32,
    (width, hex): (f32, Option<&str>),
) -> Response {
    let (rect, mut response) = ui.allocate_exact_size(Vec2::new(width, H_MD), look::get_sense(spec.enabled));
    render_picker(ui, theme, rect, &response, (*color, hex));
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Button, spec.enabled, spec.label));
    let before = *color;
    // A click toggles the popup, which stays open while the pointer works inside it
    let popup_id = Popup::default_response_id(&response);
    let open = Popup::is_id_open(ui.ctx(), popup_id);
    keep_popup_on_top(ui.ctx(), popup_id, open);
    Popup::from_toggle_button_response(&response)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| show_picker_popup(ui, theme, spec, color));
    // Callers read `changed()` for a new colour
    if *color != before {
        response.mark_changed();
    }
    a11y::annotate(ui.ctx(), &response, spec.id);
    a11y::set_expanded(ui.ctx(), &response, open);
    a11y::set_value(ui.ctx(), &response, &logic::format_hex_color(*color));
    response
}

/// The buffer to remember: the typed text while editing, the canonical hex otherwise.
fn get_color_buffer(editing: bool, text: &str, color: Color32) -> String {
    // While editing the user's own text stays
    if editing {
        text.to_owned()
    } else {
        logic::format_hex_color(color)
    }
}

/// A slider.
#[derive(Debug, Clone, Copy)]
pub struct SliderSpec<'a> {
    /// Stable `s-…` id.
    pub id: &'a str,
    /// Accessible name.
    pub label: &'a str,
    /// Lower bound.
    pub min: f64,
    /// Upper bound.
    pub max: f64,
    /// Snap step.
    pub step: f64,
    /// Unit after the shown value, e.g. `px`.
    pub suffix: &'a str,
    /// Whether the value label is shown.
    pub show_value: bool,
    /// Whether it can be changed.
    pub enabled: bool,
    /// Outer width in points (track and value label).
    pub width: f32,
}

/// The key a slider reacts to, with the value it gives.
#[allow(clippy::wildcard_enum_match_arm)] // egui::Key has ~150 variants; only the slider keys matter
fn get_slider_key_value(key: egui::Key, value: f64, spec: &SliderSpec<'_>) -> Option<f64> {
    let (min, max) = (spec.min.min(spec.max), spec.min.max(spec.max));
    // Arrows step, Page/Home/End jump to the bounds
    match key {
        egui::Key::ArrowRight | egui::Key::ArrowUp => Some(logic::step_number(value, 1, spec.step, min, max)),
        egui::Key::ArrowLeft | egui::Key::ArrowDown => {
            Some(logic::step_number(value, -1, spec.step, min, max))
        }
        egui::Key::PageUp | egui::Key::End => Some(max),
        egui::Key::PageDown | egui::Key::Home => Some(min),
        // Every other key leaves the value alone
        _ => None,
    }
}

/// Consumes the slider keys while it has focus and returns the value the first pressed one gives.
fn take_slider_value(ui: &Ui, active: bool, value: f64, spec: &SliderSpec<'_>) -> Option<f64> {
    // Keys of an unfocused or disabled slider are left alone
    if !active {
        return None;
    }
    const KEYS: [egui::Key; 8] = [
        egui::Key::ArrowRight,
        egui::Key::ArrowUp,
        egui::Key::ArrowLeft,
        egui::Key::ArrowDown,
        egui::Key::PageUp,
        egui::Key::PageDown,
        egui::Key::Home,
        egui::Key::End,
    ];
    KEYS.iter()
        .filter(|&&k| input::take_key(ui, k))
        .find_map(|&k| get_slider_key_value(k, value, spec))
}

/// The value under the pointer while it presses the track.
fn get_pointer_value(response: &Response, track: Rect, spec: &SliderSpec<'_>) -> Option<f64> {
    // Only a pressed pointer on this slider sets the value
    if !response.is_pointer_button_down_on() {
        return None;
    }
    let pos = response.interact_pointer_pos()?;
    let fraction = ((pos.x - track.left()) / track.width().max(1.0)).clamp(0.0, 1.0);
    Some(logic::value_from_fraction(
        fraction, spec.min, spec.max, spec.step,
    ))
}

/// Draws a slider: a track with a thumb and, optionally, the value with its unit at the right.
pub fn slider(ui: &mut Ui, theme: &Theme, spec: &SliderSpec<'_>, value: &mut f64) -> Response {
    render_slider_high(ui, theme, spec, value, H_MD)
}

/// The height of a slider in a card row: the line of its value (`.slider` is as high as its tallest part).
const SLIDER_LINE: f32 = 18.0;

/// A [`slider`] one line high, for the rows of a tool window's cards.
pub fn slider_row(ui: &mut Ui, theme: &Theme, spec: &SliderSpec<'_>, value: &mut f64) -> Response {
    ui.scope(|ui| {
        // A row is otherwise as high as a full control
        ui.spacing_mut().interact_size.y = SLIDER_LINE;
        render_slider_high(ui, theme, spec, value, SLIDER_LINE)
    })
    .inner
}

/// Draws a slider `height` high.
fn render_slider_high(
    ui: &mut Ui,
    theme: &Theme,
    spec: &SliderSpec<'_>,
    value: &mut f64,
    height: f32,
) -> Response {
    // The track leaves room for the value label when it is shown
    let value_w = get_value_width(spec.show_value);
    let track_size = Vec2::new((spec.width - value_w).max(40.0), height);
    let decimals = logic::decimals_for_step(spec.step);
    let before = *value;
    let inner = ui.horizontal(|ui| {
        // `.slider { gap: 10px }`
        ui.spacing_mut().item_spacing.x = 10.0;
        let (rect, response) = ui.allocate_exact_size(track_size, get_slider_sense(spec.enabled));
        // Pointer first, then keys; both snap to the step grid
        update_slider_value(ui, &response, rect, spec, value);
        paint_slider(ui, theme, &response, rect, spec, *value);
        show_slider_value(ui, theme, spec, (*value, decimals), height);
        response
    });
    let mut response = inner.inner;
    // Callers read `changed()`: a pointer or key move of the value must report it
    if (*value - before).abs() > f64::EPSILON {
        response.mark_changed();
    }
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Slider, spec.enabled, spec.label));
    // The range is published sorted so an inverted slider still reads correctly
    a11y::annotate(ui.ctx(), &response, spec.id);
    a11y::set_range(
        ui.ctx(),
        &response,
        spec.min.min(spec.max),
        spec.min.max(spec.max),
        get_published_value(*value),
    );
    a11y::set_step(ui.ctx(), &response, spec.step);
    response
}

/// Whether the arrow keys belong to the slider: it is focused and enabled.
fn is_slider_keyboard_active(focused: bool, enabled: bool) -> bool {
    focused && enabled
}

/// Applies the pointer and the keys to `value`.
fn update_slider_value(ui: &Ui, response: &Response, rect: Rect, spec: &SliderSpec<'_>, value: &mut f64) {
    let pointer = get_pointer_value(response, rect, spec);
    let active = is_slider_keyboard_active(response.has_focus(), spec.enabled);
    let keyed = take_slider_value(ui, active, *value, spec);
    // A key press wins over the pointer of the same frame; neither keeps the value
    *value = keyed.or(pointer).unwrap_or(*value);
}

/// Width reserved for the value label.
fn get_value_width(show_value: bool) -> f32 {
    // No label, no reserved space; else the 10 px gap and `.out { min-width: 36px }`
    if show_value { 46.0 } else { 0.0 }
}

/// Sensing of the slider track: focusable and draggable when enabled.
fn get_slider_sense(enabled: bool) -> Sense {
    // Disabled sliders only hover
    if enabled {
        Sense::click_and_drag()
    } else {
        Sense::hover()
    }
}

/// Width of the thumb of `.slider .track b` and its border: 14 px outside, a 2 px border.
const THUMB_DIAMETER: f32 = 14.0;
/// The border of the thumb.
const THUMB_BORDER: f32 = 2.0;
/// Height of the track (`.slider .track`).
const TRACK_HEIGHT: f32 = 4.0;

/// Paints the track, the filled part, the thumb with its shadow and the focus ring.
fn paint_slider(ui: &Ui, theme: &Theme, response: &Response, rect: Rect, spec: &SliderSpec<'_>, value: f64) {
    let colors = look::get_slider_look(theme, look::get_interaction(response, spec.enabled));
    let fraction = logic::fraction_from_value(value, spec.min, spec.max);
    let y = rect.center().y;
    // The track spans the control; the thumb is centred on the fraction and overhangs the ends, as in the design
    let x = rect.left() + rect.width() * fraction;
    let track = Rect::from_min_max(
        Pos2::new(rect.left(), y - TRACK_HEIGHT / 2.0),
        Pos2::new(rect.right(), y + TRACK_HEIGHT / 2.0),
    );
    let filled = Rect::from_min_max(track.min, Pos2::new(x, track.max.y));
    let thumb = Rect::from_center_size(Pos2::new(x, y), Vec2::splat(THUMB_DIAMETER));
    // Empty track, filled part, the shadow, then the thumb: the stroke is centred on the edge, so the circle is drawn
    // 1 px (half the border) inside the outer 14 px
    let painter = ui.painter();
    painter.rect_filled(track, 2.0, colors.track);
    crate::gradient::render_fill(
        painter,
        filled,
        2.0,
        colors.fill,
        Some((colors.fill, colors.fill_end)),
    );
    crate::shadow::render_shadow(
        painter,
        theme,
        crate::shadow::Elevation::Xs,
        thumb,
        THUMB_DIAMETER / 2.0,
    );
    painter.circle(
        thumb.center(),
        THUMB_DIAMETER / 2.0 - THUMB_BORDER / 2.0,
        colors.thumb,
        Stroke::new(THUMB_BORDER, colors.thumb_border),
    );
    painter.rect_stroke(rect, RADIUS_SM, colors.focus, StrokeKind::Inside);
}

/// Draws the value label (a real label, so it is in the accessibility tree too).
fn show_slider_value(ui: &mut Ui, theme: &Theme, spec: &SliderSpec<'_>, shown: (f64, usize), height: f32) {
    // Hidden values draw nothing
    if spec.show_value {
        render_slider_value(ui, theme, spec, shown, height);
    }
}

/// Draws the value label with its unit.
fn render_slider_value(
    ui: &mut Ui,
    theme: &Theme,
    spec: &SliderSpec<'_>,
    (value, decimals): (f64, usize),
    height: f32,
) {
    let text = format!("{}{}", format_value(value, decimals), spec.suffix);
    // The label is never interactive, so it takes the idle text colour
    let idle = look::Interaction {
        hovered: false,
        pressed: false,
        focused: false,
        enabled: spec.enabled,
    };
    let color = look::get_slider_look(theme, idle).text;
    // `.slider .out`: 12 px secondary text, at least 36 px wide, right-aligned
    ui.allocate_ui_with_layout(
        Vec2::new(36.0, height),
        egui::Layout::right_to_left(egui::Align::Center),
        |ui| {
            ui.label(
                RichText::new(text)
                    .font(crate::fonts::font(12.0, 400))
                    .color(color),
            )
        },
    );
}
