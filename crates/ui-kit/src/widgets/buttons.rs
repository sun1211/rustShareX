//! Buttons that carry more than a label: an icon in front, a key cap behind and a height of their own (`.btn.sm`,
//! `.btn .kbd`, `.btn` with an `.ic`). The plain [`super::button`] stays the label-only control.

use super::look::{self, ButtonVariant};
use super::look::{SPACE_14, SPACE_18};
use super::surfaces::{CAP_TEXT, kbd};
use crate::a11y;
use crate::icons::Icon;
use crate::theme::Theme;
use crate::theme::generated::{
    H_LG, H_MD, H_SM, ICON_MD, ICON_SM, ICON_XS, SPACE_4, SPACE_6, SPACE_8, SPACE_10,
};
use egui::{
    Color32, Label, Pos2, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2,
    WidgetInfo, accesskit,
};

/// Height of a key cap (`.kbd`).
const CAP_HEIGHT: f32 = 20.0;
/// The border of `.btn` (`border: 1px solid`): the button's width is its label and padding plus a border on each side.
const BORDER: f32 = 1.0;

/// A button with an optional icon and key cap.
#[derive(Debug, Clone, Copy)]
pub struct ButtonSpec<'a> {
    /// Stable `s-…` id.
    pub id: &'a str,
    /// Visible text and accessible name.
    pub label: &'a str,
    /// Glyph in front of the label.
    pub icon: Option<Icon>,
    /// Key cap after the label (`Enter`).
    pub hint: Option<&'a str>,
    /// Look variant.
    pub variant: ButtonVariant,
    /// The accent fill (the primary button).
    pub active: bool,
    /// Whether it reacts.
    pub enabled: bool,
    /// Height in points: the control height, or the small one (`.btn.sm`).
    pub height: f32,
}

/// Font, side padding and gap of a button of `height`: `.btn.sm` 12 px text, 10 px sides, 6 px gap; `.btn.lg` 14 px, 18 px, 8 px;
/// `.btn` 13 px, 14 px, 8 px (`sharex-design.html:268`, `:290`).
pub(super) fn get_metrics(height: f32) -> (f32, f32, f32) {
    // Three sizes, told apart by their height
    if height <= H_SM {
        (12.0, SPACE_10, SPACE_6)
    } else if height >= H_LG {
        (14.0, SPACE_18, SPACE_8)
    } else {
        (13.0, SPACE_14, SPACE_8)
    }
}

/// Where the parts of a button sit, measured from its left edge, and how wide it is.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Parts {
    /// Left of the icon.
    icon_x: f32,
    /// Left of the label.
    label_x: f32,
    /// Left of the key cap.
    cap_x: f32,
    /// Whole width.
    width: f32,
}

/// The parts of a button from the widths of its label and key cap (`None` without one) and whether it has an icon.
fn get_parts(label: f32, cap: Option<f32>, has_icon: bool, pad: f32, gap: f32) -> Parts {
    let icon_x = pad;
    // The label follows the icon and its gap, or starts at the padding
    let label_x = pad + if has_icon { ICON_MD + gap } else { 0.0 };
    // The cap follows the label with `.btn .kbd { margin-left: 4px }` on top of the gap
    let cap_x = label_x + label + gap + SPACE_4;
    // Without a cap the button ends after the label
    let end = match cap {
        Some(width) => cap_x + width,
        None => label_x + label,
    };
    Parts {
        icon_x,
        label_x,
        cap_x,
        width: end + pad,
    }
}

/// The width of a key cap holding text `text` wide (`.kbd { padding: 0 6px }`).
fn get_cap_width(text: f32) -> f32 {
    text + 2.0 * SPACE_6
}

/// The laid-out label and key cap of a button, the key cap's width when there is one, and where every part goes.
struct Measured {
    /// The label.
    label: std::sync::Arc<egui::Galley>,
    /// The key cap's width, `None` without a cap.
    cap_width: Option<f32>,
    /// Where the parts of the button go.
    parts: Parts,
}

/// Measures the parts of a button.
fn measure(ui: &Ui, spec: &ButtonSpec<'_>) -> Measured {
    let (font, pad, gap) = get_metrics(spec.height);
    // Measure the label and the cap first so the button hugs both
    let label = ui.painter().layout_no_wrap(
        spec.label.to_owned(),
        crate::fonts::font(font, 500),
        Color32::PLACEHOLDER,
    );
    let cap_text = spec.hint.unwrap_or_default().to_owned();
    let cap = ui
        .painter()
        .layout_no_wrap(cap_text, crate::fonts::font(CAP_TEXT, 500), Color32::PLACEHOLDER);
    let cap_width = spec.hint.map(|_| get_cap_width(cap.size().x));
    // The border sits outside the padding on both sides, so the parts start one border in from the button's edge
    let parts = get_parts(label.size().x, cap_width, spec.icon.is_some(), pad + BORDER, gap);
    Measured {
        label,
        cap_width,
        parts,
    }
}

/// The width a button with this spec has, for laying a row of them out before they are drawn.
pub fn measure_button_ex(ui: &Ui, spec: &ButtonSpec<'_>) -> f32 {
    measure(ui, spec).parts.width
}

/// Draws a button with its icon and key cap and returns its response.
pub fn button_ex(ui: &mut Ui, theme: &Theme, spec: &ButtonSpec<'_>) -> Response {
    render_button_ex(ui, theme, spec, 0.0)
}

/// Like [`button_ex`], but `width` wide with its parts in the middle (a button stretched by its column, `.v > .btn`).
pub fn button_wide(ui: &mut Ui, theme: &Theme, spec: &ButtonSpec<'_>, width: f32) -> Response {
    render_button_ex(ui, theme, spec, width)
}

/// A button at least `min_width` wide: the parts stay together, centred in what is left over.
fn render_button_ex(ui: &mut Ui, theme: &Theme, spec: &ButtonSpec<'_>, min_width: f32) -> Response {
    let Measured {
        label,
        cap_width,
        parts,
    } = measure(ui, spec);
    let width = parts.width.max(min_width);
    // Half of the spare width moves every part right
    let shift = (width - parts.width) / 2.0;
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(width, spec.height), look::get_sense(spec.enabled));
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Button, spec.enabled, spec.label));
    let look = look::get_button_look(
        theme,
        spec.variant,
        spec.active,
        look::get_button_interaction(&response, spec.enabled),
    );
    // Background (flat or the accent gradient) and border, then the icon, the label and the cap
    crate::gradient::render_fill(ui.painter(), rect, look::get_radius(), look.fill, look.gradient);
    ui.painter().rect_stroke(
        rect,
        look::get_radius(),
        Stroke::new(1.0, look.border),
        StrokeKind::Inside,
    );
    let middle = rect.center().y;
    spec.icon.iter().for_each(|icon| {
        let glyph = Rect::from_center_size(
            Pos2::new(rect.left() + shift + parts.icon_x + ICON_MD / 2.0, middle),
            Vec2::splat(ICON_MD),
        );
        icon.image(ICON_MD).tint(look.text).paint_at(ui, glyph);
    });
    ui.painter().galley(
        Pos2::new(rect.left() + shift + parts.label_x, middle - label.size().y / 2.0),
        label,
        look.text,
    );
    spec.hint.iter().for_each(|text| {
        // The cap is a `kbd` of the kit, put at its place inside the button
        let at = Rect::from_min_size(
            Pos2::new(rect.left() + shift + parts.cap_x, middle - CAP_HEIGHT / 2.0),
            Vec2::new(cap_width.unwrap_or_default(), CAP_HEIGHT),
        );
        let mut child = ui.new_child(UiBuilder::new().max_rect(at));
        kbd(&mut child, theme, text);
    });
    // Focus ring, then the stable id
    ui.painter().rect_stroke(
        rect.expand(2.0),
        look::get_radius(),
        look.focus,
        StrokeKind::Outside,
    );
    a11y::annotate(ui.ctx(), &response, spec.id);
    response
}

/// The side padding of a `.btn`.
const BTN_PAD: f32 = 14.0;
/// The gap between the parts of a `.btn`.
const BTN_GAP: f32 = 8.0;

/// A button that names the chosen item of a list: a glyph and the name at the left, a chevron at the right
/// (`.btn` with `justify-content: space-between`).
#[derive(Debug, Clone, Copy)]
pub struct ChoiceSpec<'a> {
    /// Stable `s-…` id.
    pub id: &'a str,
    /// The chosen name; also the accessible name.
    pub label: &'a str,
    /// The glyph of the chosen item, in the accent colour.
    pub icon: Icon,
    /// A small muted mark after the name: its stable id, accessible name and glyph.
    pub mark: Option<(&'a str, &'a str, Icon)>,
    /// Outer width.
    pub width: f32,
}

/// Draws a button that names the chosen item and returns its response.
pub fn choice_button(ui: &mut Ui, theme: &Theme, spec: &ChoiceSpec<'_>) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(spec.width, H_MD), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Button, true, spec.label));
    let ink = paint_button_box(ui, theme, rect, &response, false);
    let middle = rect.center().y;
    let glyph_at =
        |x: f32, side: f32| Rect::from_center_size(Pos2::new(x + side / 2.0, middle), Vec2::splat(side));
    let left = rect.left() + BORDER + BTN_PAD;
    spec.icon
        .image(ICON_MD)
        .tint(theme.accent.start)
        .paint_at(ui, glyph_at(left, ICON_MD));
    // The name, one gap after the glyph
    let name = ui
        .painter()
        .layout_no_wrap(spec.label.to_owned(), crate::fonts::font(13.0, 500), ink);
    let name_left = left + ICON_MD + BTN_GAP;
    let name_width = name.size().x;
    ui.painter()
        .galley(Pos2::new(name_left, middle - name.size().y / 2.0), name, ink);
    // The mark follows the name; it is a node of its own so it can be told apart
    spec.mark.iter().for_each(|(id, label, icon)| {
        let at = glyph_at(name_left + name_width + BTN_GAP, ICON_XS);
        icon.image(ICON_XS)
            .tint(theme.palette().text_tertiary)
            .paint_at(ui, at);
        let node = ui.interact(at, ui.make_persistent_id(id), Sense::hover());
        node.widget_info(|| WidgetInfo::labeled(accesskit::Role::Image, true, *label));
        a11y::annotate(ui.ctx(), &node, id);
    });
    let chevron = glyph_at(rect.right() - BORDER - BTN_PAD - ICON_SM, ICON_SM);
    Icon::ChevronDown.image(ICON_SM).tint(ink).paint_at(ui, chevron);
    a11y::annotate(ui.ctx(), &response, spec.id);
    response
}

/// A button that shows a hotkey: one key cap per key, or a text when there are no keys to show.
#[derive(Debug, Clone, Copy)]
pub struct KeysSpec<'a> {
    /// Stable `s-…` id.
    pub id: &'a str,
    /// The accessible name, and the text shown when `caps` is empty.
    pub label: &'a str,
    /// The keys, one cap each.
    pub caps: &'a [&'a str],
    /// The accent fill (a key is being recorded).
    pub active: bool,
    /// Outer width.
    pub width: f32,
}

/// The text of a hotkey button with no key to show, in its middle.
fn render_keys_text(ui: &Ui, rect: Rect, label: &str, ink: Color32) {
    let text = ui
        .painter()
        .layout_no_wrap(label.to_owned(), crate::fonts::font(13.0, 500), ink);
    let at = rect.center() - text.size() / 2.0;
    ui.painter().galley(at, text, ink);
}

/// Draws a hotkey button and returns its response.
pub fn keys_button(ui: &mut Ui, theme: &Theme, spec: &KeysSpec<'_>) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(spec.width, H_MD), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Button, true, spec.label));
    let ink = paint_button_box(ui, theme, rect, &response, spec.active);
    // The text stands in for the caps when there is no key to show
    if spec.caps.is_empty() {
        render_keys_text(ui, rect, spec.label, ink);
    }
    let widths: Vec<f32> = spec
        .caps
        .iter()
        .map(|cap| {
            let text = ui.painter().layout_no_wrap(
                (*cap).to_owned(),
                crate::fonts::font(CAP_TEXT, 500),
                Color32::PLACEHOLDER,
            );
            get_cap_width(text.size().x)
        })
        .collect();
    let row: f32 = widths.iter().sum::<f32>() + BTN_GAP * widths.len().saturating_sub(1) as f32;
    let mut x = rect.center().x - row / 2.0;
    // The caps sit side by side in the middle of the button
    for (cap, width) in spec.caps.iter().zip(widths) {
        let at = Rect::from_min_size(
            Pos2::new(x, rect.center().y - CAP_HEIGHT / 2.0),
            Vec2::new(width, CAP_HEIGHT),
        );
        let mut child = ui.new_child(UiBuilder::new().max_rect(at));
        kbd(&mut child, theme, cap);
        x += width + BTN_GAP;
    }
    a11y::annotate(ui.ctx(), &response, spec.id);
    response
}

/// Paints the fill, border and focus ring of a default `.btn` over `rect` and returns the colour of its text.
fn paint_button_box(ui: &Ui, theme: &Theme, rect: Rect, response: &Response, active: bool) -> Color32 {
    // The same colours as a kit button that is not disabled
    let look = look::get_button_look(
        theme,
        ButtonVariant::Default,
        active,
        look::get_button_interaction(response, true),
    );
    crate::gradient::render_fill(ui.painter(), rect, look::get_radius(), look.fill, look.gradient);
    ui.painter().rect_stroke(
        rect,
        look::get_radius(),
        Stroke::new(1.0, look.border),
        StrokeKind::Inside,
    );
    ui.painter().rect_stroke(
        rect.expand(2.0),
        look::get_radius(),
        look.focus,
        StrokeKind::Outside,
    );
    look.text
}

/// The padding of a big button at the sides (`.btn.big { padding: 14px 16px }`).
const BIG_PAD_X: f32 = 16.0;
/// The padding of a big button above and below.
const BIG_PAD_Y: f32 = 14.0;
/// The side of the tile of a big button (`.tile.sm`).
const BIG_TILE: f32 = 32.0;
/// The space between the tile and the texts (`.btn.big { gap: 14px }`).
const BIG_GAP: f32 = 14.0;
/// The size and line height of the title of a big button (`.btn.big .t`: 14 px / 600 on a `line-height: 1` button).
const BIG_TITLE: f32 = 14.0;
/// The size and line height of the second line (`.btn.big .s`: 12 px monospace).
const BIG_LINE: f32 = 12.0;
/// The space between the title and the second line (`.btn.big .s { margin-top: 3px }`).
const BIG_LINE_GAP: f32 = 3.0;
/// How much of the ink the second line of a primary big button keeps (`.btn.big.primary .s { opacity: .8 }`).
const BIG_PRIMARY_LINE: f32 = 0.8;

/// A big action button of a dialog (`.btn.big.block`): a small icon tile, a bold title over an optional monospace line, and an optional key cap at the
/// right edge. It is as wide as `width` and 62 px high.
#[derive(Debug, Clone, Copy)]
pub struct BigButtonSpec<'a> {
    /// Stable `s-…` id.
    pub id: &'a str,
    /// The title; also the accessible name.
    pub title: &'a str,
    /// The second line (a file name), in monospace.
    pub line: Option<&'a str>,
    /// The glyph of the tile.
    pub icon: Icon,
    /// The key cap at the right edge (`Enter`).
    pub hint: Option<&'a str>,
    /// The accent fill: the default action of the dialog.
    pub primary: bool,
    /// Whether it reacts.
    pub enabled: bool,
    /// Outer width.
    pub width: f32,
}

/// Draws a big action button and returns its response.
pub fn big_button(ui: &mut Ui, theme: &Theme, spec: &BigButtonSpec<'_>) -> Response {
    // The card is the tile's height plus the padding and the borders
    let height = BIG_TILE + 2.0 * (BIG_PAD_Y + BORDER);
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(spec.width, height), look::get_sense(spec.enabled));
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Button, spec.enabled, spec.title));
    let look = look::get_button_look(
        theme,
        ButtonVariant::Default,
        spec.primary,
        look::get_button_interaction(&response, spec.enabled),
    );
    crate::gradient::render_fill(ui.painter(), rect, look::get_radius(), look.fill, look.gradient);
    ui.painter().rect_stroke(
        rect,
        look::get_radius(),
        Stroke::new(1.0, look.border),
        StrokeKind::Inside,
    );
    // The tile: translucent white on the accent card, the accent over its subtle fill on the plain one
    let tile = Rect::from_min_size(
        rect.min + Vec2::new(BIG_PAD_X + BORDER, BIG_PAD_Y + BORDER),
        Vec2::splat(BIG_TILE),
    );
    // (the glyph follows the card's ink on the accent card, the accent on the plain one)
    let (tile_fill, glyph) = if spec.primary {
        (Color32::from_white_alpha(56), look.text)
    } else {
        (
            look::get_dimmed(theme.accent.subtle, spec.enabled),
            look::get_dimmed(theme.accent.start, spec.enabled),
        )
    };
    ui.painter()
        .rect_filled(tile, crate::theme::generated::RADIUS_SM, tile_fill);
    spec.icon
        .image(ICON_MD)
        .tint(glyph)
        .paint_at(ui, Rect::from_center_size(tile.center(), Vec2::splat(ICON_MD)));
    render_big_texts(ui, theme, spec, (rect, tile.right() + BIG_GAP), look.text);
    // The key cap ends one border and the side padding from the right edge
    spec.hint.iter().for_each(|text| {
        let cap = ui.painter().layout_no_wrap(
            (*text).to_owned(),
            crate::fonts::font(CAP_TEXT, 500),
            Color32::PLACEHOLDER,
        );
        let width = get_cap_width(cap.size().x);
        let at = Rect::from_min_size(
            Pos2::new(
                rect.right() - BIG_PAD_X - BORDER - width,
                rect.center().y - CAP_HEIGHT / 2.0,
            ),
            Vec2::new(width, CAP_HEIGHT),
        );
        let mut child = ui.new_child(UiBuilder::new().max_rect(at));
        kbd(&mut child, theme, text);
    });
    // Focus ring, then the stable id
    ui.painter().rect_stroke(
        rect.expand(2.0),
        look::get_radius(),
        look.focus,
        StrokeKind::Outside,
    );
    a11y::annotate(ui.ctx(), &response, spec.id);
    response
}

/// The title and the second line of a big button, one under the other and centred on the card: `(card, left)` is the card and where the texts
/// start; `ink` is the colour of the title. Both are labels, so the text shows up in the accessibility tree.
fn render_big_texts(
    ui: &mut Ui,
    theme: &Theme,
    spec: &BigButtonSpec<'_>,
    (card, left): (Rect, f32),
    ink: Color32,
) {
    // The second line is secondary text, or the title's ink at 80 % on the accent card
    let line_ink = if spec.primary {
        ink.gamma_multiply(BIG_PRIMARY_LINE)
    } else {
        look::get_dimmed(theme.palette().text_secondary, spec.enabled)
    };
    // The block is the title, and the gap and the line when there is one; it is centred on the card
    let block = BIG_TITLE + spec.line.map_or(0.0, |_| BIG_LINE_GAP + BIG_LINE);
    let top = card.center().y - block / 2.0;
    // Each text gets the rest of the card to the right padding; its line box is as high as its size (`line-height: 1`)
    let room = (card.right() - BIG_PAD_X - left).max(0.0);
    let title = RichText::new(spec.title)
        .font(crate::fonts::font(BIG_TITLE, 600))
        .line_height(Some(BIG_TITLE))
        .color(ink);
    render_big_label(ui, Pos2::new(left, top), room, (title, BIG_TITLE));
    // The line is monospace
    spec.line.iter().for_each(|text| {
        let line = RichText::new(*text)
            .font(egui::FontId::monospace(BIG_LINE))
            .line_height(Some(BIG_LINE))
            .color(line_ink);
        render_big_label(
            ui,
            Pos2::new(left, top + BIG_TITLE + BIG_LINE_GAP),
            room,
            (line, BIG_LINE),
        );
    });
}

/// One label of a big button at `at`: a child of the card, so the card's own cursor does not move.
fn render_big_label(ui: &mut Ui, at: Pos2, room: f32, (text, height): (RichText, f32)) {
    let mut child = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(at, Vec2::new(room, height))));
    child.add(
        Label::new(text)
            .selectable(false)
            .wrap_mode(egui::TextWrapMode::Extend),
    );
}

/// A button whose icon follows the label (`Get started →`): the same look as [`button_ex`], the icon on the right.
pub fn button_trailing(ui: &mut Ui, theme: &Theme, spec: &ButtonSpec<'_>, icon: Icon) -> Response {
    render_button_trailing(ui, theme, spec, (icon, ICON_MD))
}

/// A button that opens a menu (`+ Add… ⌄`): the glyph of the spec before the label and a 14 px chevron after it.
pub fn menu_button(ui: &mut Ui, theme: &Theme, spec: &ButtonSpec<'_>) -> Response {
    render_button_trailing(ui, theme, spec, (Icon::ChevronDown, ICON_SM))
}

/// Draws a button with the glyph of the spec (if any) before the label and `trailing` (an icon and its size) after it.
fn render_button_trailing(
    ui: &mut Ui,
    theme: &Theme,
    spec: &ButtonSpec<'_>,
    (icon, icon_size): (Icon, f32),
) -> Response {
    let (font, pad, gap) = get_metrics(spec.height);
    let label = ui.painter().layout_no_wrap(
        spec.label.to_owned(),
        crate::fonts::font(font, 500),
        Color32::PLACEHOLDER,
    );
    // Padding and border, the glyph and its gap when there is one, the label, the gap, then the icon
    let edge = pad + BORDER;
    // A leading glyph takes its own slot and the gap after it
    let lead = if spec.icon.is_some() { ICON_MD + gap } else { 0.0 };
    let width = edge + lead + label.size().x + gap + icon_size + edge;
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(width, spec.height), look::get_sense(spec.enabled));
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Button, spec.enabled, spec.label));
    let look = look::get_button_look(
        theme,
        spec.variant,
        spec.active,
        look::get_button_interaction(&response, spec.enabled),
    );
    crate::gradient::render_fill(ui.painter(), rect, look::get_radius(), look.fill, look.gradient);
    ui.painter().rect_stroke(
        rect,
        look::get_radius(),
        Stroke::new(1.0, look.border),
        StrokeKind::Inside,
    );
    let middle = rect.center().y;
    // The leading glyph, the label, then the icon after it
    let label_width = label.size().x;
    spec.icon.iter().for_each(|lead_icon| {
        let glyph = Rect::from_center_size(
            Pos2::new(rect.left() + edge + ICON_MD / 2.0, middle),
            Vec2::splat(ICON_MD),
        );
        lead_icon.image(ICON_MD).tint(look.text).paint_at(ui, glyph);
    });
    ui.painter().galley(
        Pos2::new(rect.left() + edge + lead, middle - label.size().y / 2.0),
        label,
        look.text,
    );
    let glyph = Rect::from_center_size(
        Pos2::new(
            rect.left() + edge + lead + label_width + gap + icon_size / 2.0,
            middle,
        ),
        Vec2::splat(icon_size),
    );
    icon.image(icon_size).tint(look.text).paint_at(ui, glyph);
    ui.painter().rect_stroke(
        rect.expand(2.0),
        look::get_radius(),
        look.focus,
        StrokeKind::Outside,
    );
    a11y::annotate(ui.ctx(), &response, spec.id);
    response
}

/// The height of an [`effect_row`]: 8 px padding, a 16 px line and a 1 px border on each side.
const ROW_BUTTON_H: f32 = 34.0;
/// The padding and border at the left of a row (`.fx-item { padding: 8px 10px; border: 1px }`).
const ROW_BUTTON_LEFT: f32 = 11.0;
/// The gap between the glyph and the text (`.fx-item { gap: 10px }`).
const ROW_BUTTON_GAP: f32 = 10.0;

/// The opacity of a row that does nothing.
fn get_row_opacity(enabled: bool) -> f32 {
    // A disabled control fades (`.disabled { opacity: .45 }`)
    if enabled { 1.0 } else { 0.45 }
}

/// The fill of a row: the control colour, the hover colour under the pointer.
fn get_row_fill(theme: &Theme, hovered: bool, enabled: bool) -> Color32 {
    let palette = theme.palette();
    // Only a row that reacts lights up
    if hovered && enabled {
        palette.control_hover
    } else {
        palette.control_bg
    }
}

/// A full-width button row with an accent glyph and its text at the left (`.fx-item`, one effect of the editor's browser).
pub fn effect_row(ui: &mut Ui, theme: &Theme, id: &str, label: &str, icon: &str, enabled: bool) -> Response {
    let size = Vec2::new(ui.available_width(), ROW_BUTTON_H);
    let (rect, response) = ui.allocate_exact_size(size, look::get_sense(enabled));
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Button, enabled, label));
    let opacity = get_row_opacity(enabled);
    let palette = theme.palette();
    let fill = get_row_fill(theme, response.hovered(), enabled);
    ui.painter().rect(
        rect,
        look::get_radius(),
        fill.gamma_multiply(opacity),
        Stroke::new(1.0, palette.border.gamma_multiply(opacity)),
        StrokeKind::Inside,
    );
    // The glyph, then the text, both on the row's middle line
    let glyph = Rect::from_center_size(
        Pos2::new(rect.left() + ROW_BUTTON_LEFT + ICON_MD / 2.0, rect.center().y),
        Vec2::splat(ICON_MD),
    );
    // A name neither icon set has leaves its place empty, as the old window did
    if let Some(image) = crate::icons::named_icon(icon, ICON_MD) {
        image
            .tint(theme.accent.start.gamma_multiply(opacity))
            .paint_at(ui, glyph);
    }
    let ink = palette.text.gamma_multiply(opacity);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), crate::fonts::font(13.0, 400), ink);
    let at = Pos2::new(
        glyph.right() + ROW_BUTTON_GAP,
        rect.center().y - galley.size().y / 2.0,
    );
    ui.painter().galley(at, galley, ink);
    ui.painter().rect_stroke(
        rect.expand(2.0),
        look::get_radius(),
        look::get_focus_stroke(theme, response.has_focus()),
        StrokeKind::Outside,
    );
    a11y::annotate(ui.ctx(), &response, id);
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F3] A button with an icon, a label and a key cap lays them out in that order with the gaps of `.btn`.
    #[test]
    fn the_parts_follow_each_other_with_the_button_gap() {
        // 12 px padding, 8 px gap, a 16 px icon, a 50 px label and a 30 px cap
        let parts = get_parts(50.0, Some(30.0), true, 12.0, 8.0);
        assert_eq!(parts.icon_x, 12.0);
        assert_eq!(parts.label_x, 12.0 + 16.0 + 8.0);
        // The cap starts after the label, the gap and the 4 px margin of `.btn .kbd`
        assert_eq!(parts.cap_x, 36.0 + 50.0 + 8.0 + 4.0);
        assert_eq!(parts.width, parts.cap_x + 30.0 + 12.0);
    }

    /// Covers: [F3] Without an icon and a cap the button is its label and the two paddings, like the plain button.
    #[test]
    fn a_plain_label_gets_only_the_padding() {
        let parts = get_parts(50.0, None, false, 12.0, 8.0);
        assert_eq!(parts.label_x, 12.0);
        assert_eq!(parts.width, 74.0);
    }

    /// Covers: [F3] The small button uses the small numbers, the others the control ones.
    #[test]
    fn the_small_button_has_its_own_metrics() {
        assert_eq!(get_metrics(28.0), (12.0, 10.0, 6.0));
        assert_eq!(get_metrics(34.0), (13.0, 14.0, 8.0));
    }
}
