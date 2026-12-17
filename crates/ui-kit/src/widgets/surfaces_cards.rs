//! Cards, banners, the drop zone, the key/value grid, the status bar and the capsule (K-4 of the UI parity plan).
//!
//! Original: none (design-kit surfaces). Ported from: `$TS docs/design/v2/sharex-design.html` (`.banner` L395, `.dropzone` L504,
//! `.kv` L399, `.statusbar` L441, `.capsule` L352) and `packages/ui-dom/src/primitives/surfaces.tsx`. Colours come from the theme; the
//! functions only lay out and paint.

use super::look;
use super::surfaces::{StatusKind, separator};
use crate::a11y;
use crate::icons::Icon;
use crate::theme::Theme;
use crate::theme::generated::{
    ICON_LG, ICON_SM, ICON_XS, RADIUS_MD, RADIUS_PILL, RADIUS_SM, SPACE_6, SPACE_10, SPACE_12,
};
use egui::{
    Color32, Label, Margin, Pos2, Rect, Response, RichText, Sense, Shape, Stroke, Ui, UiBuilder, Vec2,
    WidgetInfo, accesskit,
};

// ---------------------------------------------------------------- capsule

/// The height of a capsule (`.capsule { height: 22px }`).
const CAPSULE_HEIGHT: f32 = 22.0;
/// The padding at the sides of a capsule (`padding: 0 9px`).
const CAPSULE_PAD: f32 = 9.0;

/// Draws a read-only accent pill (zoom level, counters) named by its text.
pub fn capsule(ui: &mut Ui, theme: &Theme, id: &str, text: &str) -> Response {
    render_capsule(ui, theme, id, (None, text))
}

/// The height and the side padding of a `.badge`.
const BADGE_HEIGHT: f32 = 22.0;
/// The side padding of a `.badge`.
const BADGE_PAD: f32 = 9.0;

/// The width a [`badge`] with this text takes, for placing it in a row.
pub fn measure_badge(ui: &Ui, text: &str) -> f32 {
    let font = crate::fonts::font(12.0, 500);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, Color32::PLACEHOLDER);
    galley.size().x + 2.0 * BADGE_PAD
}

/// Draws a grey count pill (`.badge`): 12 px secondary text on the pressed-control colour.
pub fn badge(ui: &mut Ui, theme: &Theme, id: &str, text: &str) -> Response {
    let p = theme.palette();
    render_badge(ui, id, text, (p.control_pressed, p.text_secondary, Stroke::NONE))
}

/// Draws the accent pill (`.badge.accent`): the accent colour with the accent's ink (the current step of a wizard).
pub fn badge_accent(ui: &mut Ui, theme: &Theme, id: &str, text: &str) -> Response {
    render_badge(
        ui,
        id,
        text,
        (theme.accent.start, theme.accent.foreground, Stroke::NONE),
    )
}

/// Draws the outlined pill (`.badge.outline`): no fill, a 1 px control border, secondary words (a step that is not the current one).
pub fn badge_outline(ui: &mut Ui, theme: &Theme, id: &str, text: &str) -> Response {
    let p = theme.palette();
    let border = Stroke::new(1.0, p.control_border);
    render_badge(ui, id, text, (Color32::TRANSPARENT, p.text_secondary, border))
}

/// How much of the colour the pill of a toned badge shows (`color-mix(in srgb, <tone> 16%, transparent)`).
const BADGE_TONE_SHARE: f32 = 0.16;

/// Draws a green pill (`.badge.success`): the success colour as the words and at 16 % as the pill.
pub fn badge_success(ui: &mut Ui, theme: &Theme, id: &str, text: &str) -> Response {
    let tone = theme.palette().success;
    render_badge(
        ui,
        id,
        text,
        (tone.gamma_multiply(BADGE_TONE_SHARE), tone, Stroke::NONE),
    )
}

/// The pill of a badge in `fill` with the words in `ink`.
fn render_badge(
    ui: &mut Ui,
    id: &str,
    text: &str,
    (fill, ink, stroke): (Color32, Color32, Stroke),
) -> Response {
    let size = Vec2::new(measure_badge(ui, text), BADGE_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Label, true, text));
    // The pill, then the words on its middle
    ui.painter()
        .rect(rect, RADIUS_PILL, fill, stroke, egui::StrokeKind::Inside);
    let font = crate::fonts::font(12.0, 500);
    let align = egui::Align2::CENTER_CENTER;
    ui.painter().text(rect.center(), align, text, font, ink);
    a11y::annotate(ui.ctx(), &response, id);
    response
}

/// Draws a capsule with a 12 px glyph 6 px before its text (`.capsule .ic`).
pub fn capsule_icon(ui: &mut Ui, theme: &Theme, id: &str, icon: Icon, text: &str) -> Response {
    render_capsule(ui, theme, id, (Some(icon), text))
}

/// The capsule: the accent gradient pill, the glyph (when there is one) and the 12 px / 500 text in the accent's ink.
fn render_capsule(ui: &mut Ui, theme: &Theme, id: &str, (icon, text): (Option<Icon>, &str)) -> Response {
    let (fill, fg) = look::get_capsule_look(theme);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), crate::fonts::font(12.0, 500), fg);
    // The glyph and its gap come before the text
    let glyph = icon.map_or(0.0, |_| ICON_XS + SPACE_6);
    let size = Vec2::new(2.0 * CAPSULE_PAD + glyph + galley.size().x, CAPSULE_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Group, true, text));
    // The pill: the accent gradient, `--sx-accent-gradient`
    crate::gradient::render_fill(
        ui.painter(),
        rect,
        RADIUS_PILL,
        fill,
        Some((theme.accent.start, theme.accent.end)),
    );
    let mut x = rect.left() + CAPSULE_PAD;
    // The glyph on the middle line, then the text
    icon.iter().for_each(|icon| {
        icon.image(ICON_XS).tint(fg).paint_at(
            ui,
            Rect::from_center_size(
                Pos2::new(x + ICON_XS / 2.0, rect.center().y),
                Vec2::splat(ICON_XS),
            ),
        );
        x += glyph;
    });
    ui.painter()
        .galley(Pos2::new(x, rect.center().y - galley.size().y / 2.0), galley, fg);
    a11y::annotate(ui.ctx(), &response, id);
    response
}

// ---------------------------------------------------------------- status bar

/// The height of a status bar (`.statusbar { height: 32px }`).
const STATUS_HEIGHT: f32 = 32.0;
/// The padding at the sides of a status bar (`padding: 0 14px`).
const STATUS_PAD: f32 = 14.0;

/// A footer status bar: `segments` separated by dividers, published as one status region.
pub fn status_bar(ui: &mut Ui, theme: &Theme, id: &str, segments: &[&str]) -> Response {
    render_status_bar(ui, theme, id, (None, segments))
}

/// A status bar that starts with a 14 px glyph in the secondary colour (`.statusbar .ic`).
pub fn status_bar_icon(ui: &mut Ui, theme: &Theme, id: &str, icon: Icon, segments: &[&str]) -> Response {
    render_status_bar(ui, theme, id, (Some(icon), segments))
}

/// The bar: the toolbar colour with a 1 px line along its top, 14 px of padding, the items on the middle line 12 px apart.
fn render_status_bar(
    ui: &mut Ui,
    theme: &Theme,
    id: &str,
    (icon, segments): (Option<Icon>, &[&str]),
) -> Response {
    let p = theme.palette();
    status_bar_with(ui, theme, (id, &segments.join(" · ")), |row| {
        // The glyph first, when there is one
        icon.iter().for_each(|icon| {
            row.add(icon.image(ICON_SM).tint(p.text_secondary));
        });
        // Dividers go between segments only
        for (i, text) in segments.iter().enumerate() {
            // The first segment has nothing before it
            if i > 0 {
                separator(
                    row,
                    theme,
                    &a11y::make_id(&["status", "sep", &i.to_string()]),
                    true,
                );
            }
            row.label(RichText::new(*text).color(p.text_secondary).size(12.0));
        }
    })
}

/// A status bar whose items the caller draws on the bar's row (`content` gets the row: left to right, on the middle line, 12 px apart);
/// `(id, label)` name it as one status region.
pub fn status_bar_with(
    ui: &mut Ui,
    theme: &Theme,
    (id, label): (&str, &str),
    content: impl FnOnce(&mut Ui),
) -> Response {
    let p = theme.palette();
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), STATUS_HEIGHT), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, p.bg_toolbar);
    ui.painter()
        .hline(rect.x_range(), rect.top() + 0.5, Stroke::new(1.0, p.border));
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Status, true, label));
    a11y::annotate(ui.ctx(), &response, id);
    // The items in a child that starts after the padding and is as high as the bar
    let mut row = ui.new_child(
        UiBuilder::new()
            .max_rect(Rect::from_min_max(
                Pos2::new(rect.left() + STATUS_PAD, rect.top()),
                Pos2::new(rect.right() - STATUS_PAD, rect.bottom()),
            ))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    row.spacing_mut().item_spacing.x = SPACE_12;
    content(&mut row);
    response
}

// ---------------------------------------------------------------- banner

/// The padding of a banner: 10 px above and below, 12 px at the sides.
const BANNER_MARGIN: Margin = Margin {
    left: 12,
    right: 12,
    top: 10,
    bottom: 10,
};

/// The glyph and the tone of a banner kind.
fn get_banner_look(theme: &Theme, kind: StatusKind) -> (Icon, Color32) {
    let p = theme.palette();
    // Each kind has its own glyph and palette colour (`--c`)
    match kind {
        StatusKind::Success => (Icon::CircleCheck, p.success),
        StatusKind::Warning => (Icon::TriangleAlert, p.warning),
        StatusKind::Error => (Icon::CircleX, p.error),
        StatusKind::Info => (Icon::Info, theme.accent.start),
    }
}

/// A message box in a tone (`.banner`): an 18 px glyph and the text, 10 px apart, in a 6 px box with the tone at 40 % as its border and at 12 % as its fill.
pub fn banner(ui: &mut Ui, theme: &Theme, id: &str, kind: StatusKind, text: &str) -> Response {
    let (icon, tone) = get_banner_look(theme, kind);
    let inner = egui::Frame::new()
        .fill(tone.gamma_multiply(0.12))
        .stroke(Stroke::new(1.0, tone.gamma_multiply(0.40)))
        .corner_radius(RADIUS_SM)
        .inner_margin(BANNER_MARGIN)
        .show(ui, |ui| {
            // The box spans the width it is given; the glyph and the text sit on one middle line
            ui.set_width(ui.available_width());
            ui.spacing_mut().interact_size.y = ICON_LG;
            ui.spacing_mut().item_spacing.x = SPACE_10;
            ui.horizontal(|ui| {
                ui.add(icon.image(ICON_LG).tint(tone));
                ui.add(Label::new(RichText::new(text).size(13.0).color(theme.palette().text)).wrap());
            });
        });
    // The whole box is one status node
    let response = ui.interact(inner.response.rect, ui.scope_id().with(id), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Status, true, text));
    a11y::annotate(ui.ctx(), &response, id);
    response
}

// ---------------------------------------------------------------- drop zone

/// The padding of a drop zone (`.dropzone { padding: 24px }`).
const DROP_PAD: f32 = 24.0;
/// The border of a drop zone (`.dashed { border: 1.5px dashed }`).
const DROP_BORDER: f32 = 1.5;
/// The size of the glyph of a drop zone.
const DROP_ICON: f32 = 28.0;
/// The length of a dash and of the gap after it.
const DASH: f32 = 4.0;
/// The border of a filling drop zone as the old app's window draws it (`s-tool-08`): its 1.5 px come out 1 px wide, dashes of
/// 3 with gaps of 2.
const FILL_BORDER: (f32, f32, f32) = (1.0, 3.0, 2.0);

/// The outline of a rounded rectangle as a list of points: the corners are quarter circles of 6 steps.
fn get_rounded_outline(rect: Rect, radius: f32) -> Vec<Pos2> {
    let mut points = Vec::new();
    // The four corners, clockwise from the top left: (centre, first angle)
    let corners = [
        (Pos2::new(rect.left() + radius, rect.top() + radius), 180.0_f32),
        (Pos2::new(rect.right() - radius, rect.top() + radius), 270.0),
        (Pos2::new(rect.right() - radius, rect.bottom() - radius), 0.0),
        (Pos2::new(rect.left() + radius, rect.bottom() - radius), 90.0),
    ];
    // Each corner is an arc of 90 degrees
    for (centre, start) in corners {
        for step in 0..=6 {
            let angle = (start + 15.0 * step as f32).to_radians();
            points.push(centre + Vec2::new(angle.cos(), angle.sin()) * radius);
        }
    }
    // Close the outline at its first point
    points.push(points[0]);
    points
}

/// A place to drop files (`.dropzone`): the 28 px glyph in the tertiary colour with the text 6 px under it, centred, inside a 1.5 px dashed border in the hover border colour.
pub fn drop_zone(ui: &mut Ui, theme: &Theme, id: &str, icon: Icon, text: &str) -> Response {
    // As wide as the column, the content inside the padding
    let p = theme.palette();
    let width = ui.available_width();
    let inner = egui::Frame::new()
        .inner_margin(Margin::same((DROP_PAD + DROP_BORDER) as i8))
        .show(ui, |ui| {
            // The content is centred in the width the zone is given
            ui.set_width(width - 2.0 * (DROP_PAD + DROP_BORDER));
            ui.vertical_centered(|ui| {
                ui.spacing_mut().item_spacing.y = SPACE_6;
                ui.add(icon.image(DROP_ICON).tint(p.text_tertiary));
                ui.label(
                    RichText::new(text)
                        .size(13.0)
                        .line_height(Some(18.0))
                        .color(p.text_secondary),
                );
            });
        });
    paint_drop_border(ui, theme, inner.response.rect, (DROP_BORDER, DASH, DASH));
    let response = ui.interact(inner.response.rect, ui.scope_id().with(id), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Group, true, text));
    a11y::annotate(ui.ctx(), &response, id);
    response
}

/// The dashes of a drop zone, half a border inside its rectangle: `border` is the width, the dash and the gap.
fn paint_drop_border(ui: &Ui, theme: &Theme, rect: Rect, (width, dash, gap): (f32, f32, f32)) {
    let outline = get_rounded_outline(rect.shrink(width / 2.0), RADIUS_MD);
    let line = Stroke::new(width, theme.palette().control_border_hover);
    ui.painter().extend(Shape::dashed_line(&outline, line, dash, gap));
}

/// The height of a filling drop zone's words: glyph 28, 6, title 18, 6, hint 16.
const DROP_BLOCK: f32 = 74.0;

/// A [`drop_zone`] that takes `height` and centres a glyph, a medium title and a faint hint line in it (`.dropzone .medium`,
/// `.small.faint`).
pub fn drop_zone_filling(
    ui: &mut Ui,
    theme: &Theme,
    id: &str,
    icon: Icon,
    (title, hint): (&str, &str),
    height: f32,
) -> Response {
    // All the width, and the height asked for but never less than the words need
    let p = theme.palette();
    let size = Vec2::new(ui.available_width(), height.max(DROP_BLOCK + 2.0 * DROP_PAD));
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    paint_drop_border(ui, theme, rect, FILL_BORDER);
    // The block sits in the middle, inside the padding
    let room = Vec2::new(rect.width() - 2.0 * DROP_PAD, DROP_BLOCK);
    let block = UiBuilder::new().max_rect(Rect::from_center_size(rect.center(), room));
    ui.new_child(block).vertical_centered(|ui| {
        ui.spacing_mut().item_spacing.y = SPACE_6;
        ui.add(icon.image(DROP_ICON).tint(p.text_tertiary));
        ui.label(
            RichText::new(title)
                .font(crate::fonts::font(13.0, 500))
                .line_height(Some(18.0))
                .color(p.text_secondary),
        );
        ui.label(
            RichText::new(hint)
                .size(12.0)
                .line_height(Some(16.0))
                .color(p.text_tertiary),
        );
    });
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Group, true, title));
    a11y::annotate(ui.ctx(), &response, id);
    response
}

// ---------------------------------------------------------------- region frame

/// The width of the frame around a region (`border: 2px dashed #ff4d4d`).
const REGION_LINE: f32 = 2.0;
/// The length of its dashes and of the gaps between them (measured on the old picture `s-cap-04`).
const REGION_DASH: f32 = 5.0;

/// The frame around the region being captured or recorded: red dashes just inside `area`.
pub fn region_frame(painter: &egui::Painter, area: Rect) {
    // The line runs half its width inside the region
    let inner = area.shrink(REGION_LINE / 2.0);
    let outline = [
        inner.left_top(),
        inner.right_top(),
        inner.right_bottom(),
        inner.left_bottom(),
        inner.left_top(),
    ];
    let stroke = Stroke::new(REGION_LINE, egui::Color32::from_rgb(0xff, 0x4d, 0x4d));
    painter.extend(Shape::dashed_line(&outline, stroke, REGION_DASH, REGION_DASH));
}

// ---------------------------------------------------------------- drop tile

/// The corner radius of the drop window's card (`.sx-drop { border-radius: 22px }`).
const TILE_RADIUS: f32 = 22.0;
/// The border of the drop window's card (`border: 2px dashed`).
const TILE_BORDER: f32 = 2.0;
/// The size of its glyph.
const TILE_ICON: f32 = 24.0;
/// The space between its glyph and its text (`.g6`).
const TILE_GAP: f32 = 6.0;
/// The length of a dash and of the gap after it, as the old picture draws a 2 px dashed border.
const TILE_DASH: (f32, f32) = (6.0, 4.0);
/// The height of the line of its text (`line-height: 16px`).
const TILE_LINE: f32 = 16.0;
/// The share of the elevated colour in the card's fill (`color-mix(in srgb, bg-elevated 70%, transparent)`).
const TILE_FILL_SHARE: f32 = 0.7;

/// The outline of the card where the old picture starts its dashes: at the end of the top left corner, so the first dash of the top edge
/// begins where that edge does and the pattern then runs clockwise.
fn get_tile_outline(rect: Rect, radius: f32) -> Vec<Pos2> {
    let mut points = get_rounded_outline(rect, radius);
    // Drop the closing point, start at the end of the first corner's arc (7 points), close at the new start
    points.pop();
    points.rotate_left(6);
    points.push(points[0]);
    points
}

/// The colours of the drop window's card.
struct TileLook {
    /// Fill of the card.
    fill: Color32,
    /// Colour of the dashes.
    border: Color32,
    /// Colour of the glyph (`.ic.muted`: tertiary).
    tone: Color32,
    /// Colour of the text (`.muted`: secondary).
    label: Color32,
}

/// The colours of the card: muted while idle, the accent while something is dragged over it (`.sx-drop[data-hover="true"]`).
fn get_drop_tile_look(theme: &Theme, hover: bool) -> TileLook {
    let p = theme.palette();
    // A hovered card is tinted and outlined in the accent
    if hover {
        TileLook {
            fill: theme.accent.subtle_hover,
            border: theme.accent.start,
            tone: theme.accent.start,
            label: theme.accent.start,
        }
    } else {
        TileLook {
            fill: p.bg_elevated.gamma_multiply(TILE_FILL_SHARE),
            border: p.control_border_hover,
            tone: p.text_tertiary,
            label: p.text_secondary,
        }
    }
}

/// The card of the drop window (`.sx-drop`): it fills the room it is given with a 22 px rounded fill and a 2 px dashed border, and
/// centres a 24 px glyph with the 12 px text 6 px under it. `hover` tells that something is dragged over it.
pub fn drop_tile(ui: &mut Ui, theme: &Theme, id: &str, (icon, text): (Icon, &str), hover: bool) -> Response {
    let look = get_drop_tile_look(theme, hover);
    let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Group, true, text));
    let label = ui
        .painter()
        .layout_no_wrap(text.to_owned(), crate::fonts::font(12.0, 500), look.label);
    // The glyph and the text's line form one block centred in the card
    let block = TILE_ICON + TILE_GAP + TILE_LINE;
    let top = rect.center().y - block / 2.0;
    let glyph = Rect::from_center_size(
        Pos2::new(rect.center().x, top + TILE_ICON / 2.0),
        Vec2::splat(TILE_ICON),
    );
    // The text sits in the middle of its 16 px line
    let text_at = Pos2::new(
        rect.center().x - label.size().x / 2.0,
        top + TILE_ICON + TILE_GAP + (TILE_LINE - label.size().y) / 2.0,
    );
    // The fill covers the border box; the dashes run along the middle of the border
    let painter = ui.painter();
    painter.rect_filled(rect, TILE_RADIUS, look.fill);
    let outline = get_tile_outline(rect.shrink(TILE_BORDER / 2.0), TILE_RADIUS - TILE_BORDER / 2.0);
    painter.extend(Shape::dashed_line(
        &outline,
        Stroke::new(TILE_BORDER, look.border),
        TILE_DASH.0,
        TILE_DASH.1,
    ));
    painter.galley(text_at, label, look.label);
    icon.image(TILE_ICON).tint(look.tone).paint_at(ui, glyph);
    a11y::annotate(ui.ctx(), &response, id);
    response
}

// ---------------------------------------------------------------- menu card

/// The padding of a menu card (`.menu { padding: 4px }`).
const MENU_PAD: i8 = 4;

/// The card of a menu that fills its own window (`.menu`): the elevated fill, a 1 px strong border, medium corners and 4 px of padding. It is
/// `width` wide (border included) and as high as its rows; the rows are laid out by `add`.
pub fn menu_card<R>(
    ui: &mut Ui,
    theme: &Theme,
    width: f32,
    add: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<R> {
    let p = theme.palette();
    egui::Frame::new()
        .fill(p.bg_elevated)
        .stroke(Stroke::new(1.0, p.border_strong))
        .corner_radius(RADIUS_MD)
        .inner_margin(Margin::same(MENU_PAD))
        .show(ui, |ui| {
            // The rows fill the card inside its border and padding
            ui.set_width(width - 2.0 - 2.0 * f32::from(MENU_PAD));
            add(ui)
        })
}

// ---------------------------------------------------------------- key / value grid

/// The width of the label column (`.kv { grid-template-columns: 180px 1fr }`).
const KV_LABEL_WIDTH: f32 = 180.0;
/// The space between the columns and between the rows (`gap: 6px 14px`).
const KV_GAP_X: f32 = 14.0;
/// The space between two rows.
const KV_GAP_Y: f32 = 6.0;

/// A list of labelled values (`.kv`): the label column 180 px wide in the secondary colour, 14 px, then the value in the text colour (it breaks anywhere to fit), rows 6 px apart.
pub fn kv_grid(ui: &mut Ui, theme: &Theme, id: &str, rows: &[(&str, &str)]) -> Response {
    let p = theme.palette();
    let inner = ui.scope(|ui| {
        // The rows sit 6 px apart, a row is as high as its text
        ui.spacing_mut().item_spacing = Vec2::new(KV_GAP_X, KV_GAP_Y);
        ui.spacing_mut().interact_size.y = 0.0;
        // One line per pair
        for (label, value) in rows {
            ui.horizontal_top(|ui| {
                // The label column keeps its width whatever the label is
                ui.allocate_ui(Vec2::new(KV_LABEL_WIDTH, 0.0), |ui| {
                    ui.set_width(KV_LABEL_WIDTH);
                    ui.label(RichText::new(*label).size(13.0).color(p.text_secondary));
                });
                // The value takes the rest and breaks anywhere (`word-break: break-all`)
                let mut job = egui::text::LayoutJob::single_section(
                    (*value).to_owned(),
                    egui::TextFormat {
                        font_id: egui::FontId::proportional(13.0),
                        color: p.text,
                        ..egui::TextFormat::default()
                    },
                );
                job.wrap.break_anywhere = true;
                ui.add(Label::new(job).wrap());
            });
        }
    });
    let response = ui.interact(inner.response.rect, ui.scope_id().with(id), Sense::hover());
    response.widget_info(|| WidgetInfo::new(egui::Role::GenericContainer));
    a11y::annotate(ui.ctx(), &response, id);
    response
}
