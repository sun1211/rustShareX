//! The small status tile and the status pill of a list row (`.tile.sm` and `.badge` of the Electron kit).
//!
//! Original: none (a design-kit surface). Ported from: `$TS packages/ui-dom/src/theme/generated/kit-css.ts` (`.tile`,
//! `.tile.sm`, `.badge`, `.badge.success|warning|error`) and `primitives/surfaces.tsx` (`Tile`). The checklist page draws one of
//! each per row; the colours are the same family as the head tile of a dialog ([`TileTone`]).

use super::overlay_card::{TileTone, get_tile_colors};
use crate::icons::Icon;
use crate::theme::Theme;
use crate::theme::generated::{RADIUS_PILL, RADIUS_SM};
use egui::{Color32, Rect, Response, Sense, Ui, Vec2, WidgetInfo, accesskit};

/// Side of the small tile (`.tile.sm`).
const TILE_SM: f32 = 32.0;
/// Size of the glyph in the small tile (`.tile.sm .ic`).
const TILE_GLYPH_SM: f32 = 16.0;
/// Height of a pill (`.badge`).
const PILL_HEIGHT: f32 = 22.0;
/// Side padding of a pill (`.badge { padding: 0 9px }`).
const PILL_PAD: f32 = 9.0;
/// Gap between the glyph and the text of a pill (`.badge { gap: 6px }`).
const PILL_GAP: f32 = 6.0;
/// Size of the glyph in a pill (the `Icon` of `checklist-list.tsx` is 12 px).
const PILL_GLYPH: f32 = 12.0;
/// Size of the text in a pill (`font-size: 12px`).
const PILL_TEXT: f32 = 12.0;

/// The fill and text colour of a pill: the tone's colour at 16 % over the surface, or the grey of a pressed control.
fn get_pill_colors(theme: &Theme, tone: TileTone) -> (Color32, Color32) {
    let p = theme.palette();
    // `.badge.success|warning|error` mix 16 % of their colour; the plain `.badge` is the pressed-control grey; accent has no pill here
    match tone {
        TileTone::Success => (p.success.gamma_multiply(0.16), p.success),
        TileTone::Warning => (p.warning.gamma_multiply(0.16), p.warning),
        TileTone::Error => (p.error.gamma_multiply(0.16), p.error),
        TileTone::Accent | TileTone::Neutral => (p.control_pressed, p.text_secondary),
    }
}

/// The 32 px tile of a row with its 16 px glyph (`.tile.sm`); `label` is its accessible name.
pub fn status_tile(ui: &mut Ui, theme: &Theme, icon: Icon, tone: TileTone, label: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(TILE_SM), Sense::hover());
    let (fill, glyph) = get_tile_colors(theme, tone);
    // The tile, then the glyph in its middle, then the name for screen readers
    ui.painter().rect_filled(rect, RADIUS_SM, fill);
    icon.image(TILE_GLYPH_SM).tint(glyph).paint_at(
        ui,
        Rect::from_center_size(rect.center(), Vec2::splat(TILE_GLYPH_SM)),
    );
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Image, true, label));
    response
}

/// A status pill: a capsule 22 px high with a 12 px glyph and the text (`.badge`). It keeps the width of its content.
pub fn status_pill(ui: &mut Ui, theme: &Theme, icon: Icon, tone: TileTone, text: &str) -> Response {
    let (fill, color) = get_pill_colors(theme, tone);
    let font = crate::fonts::font(PILL_TEXT, 500);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, color);
    // The pill is its two paddings, the glyph, the gap and the text wide
    let width = PILL_PAD * 2.0 + PILL_GLYPH + PILL_GAP + galley.size().x;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, PILL_HEIGHT), Sense::hover());
    ui.painter().rect_filled(rect, RADIUS_PILL, fill);
    // The glyph and the text sit on the pill's middle line
    let glyph = Rect::from_center_size(
        egui::pos2(rect.left() + PILL_PAD + PILL_GLYPH / 2.0, rect.center().y),
        Vec2::splat(PILL_GLYPH),
    );
    icon.image(PILL_GLYPH).tint(color).paint_at(ui, glyph);
    let origin = egui::pos2(
        rect.left() + PILL_PAD + PILL_GLYPH + PILL_GAP,
        rect.center().y - galley.size().y / 2.0,
    );
    ui.painter().galley(origin, galley, color);
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Label, true, text));
    response
}
