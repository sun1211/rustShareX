//! The overlay card of the design (`.overlay-card` with `.dlg-head`, `.dlg-body` and `.dlg-foot`): a modal card on the scrim
//! with an icon tile and a title at the top, a padded body that scrolls when it is taller than the window, and a footer bar
//! whose buttons end at the right edge. The history windows draw their statistics, import, settings, edit-item and prompt
//! overlays with it. The geometry is the CSS of `docs/design/v2/sharex-design.html`; the decisions are in the `get_*`
//! functions, the `render_*` functions only draw.

use super::dialog::{CardLook, DialogSpec, mark_shown, show_modal};
use super::{ButtonVariant, IconButtonSpec, icon_button};
use crate::icons::Icon;
use crate::theme::Theme;
use crate::theme::generated::{H_MD, RADIUS_LG, RADIUS_MD, TILE};
use egui::{
    Align, Align2, Color32, Context, CornerRadius, FontId, Frame, Id, Layout, Margin, Pos2, Rect, ScrollArea,
    Sense, Shadow, Ui, UiBuilder, Vec2, accesskit,
};

/// The card's own border, outside its content.
const BORDER: f32 = 1.0;
/// The side padding of the head, the body and the footer (`padding: … 20px`).
const SIDE: f32 = 20.0;
/// The space above the head's tile (`.dlg-head { padding: 18px 20px 6px }`).
const HEAD_TOP: f32 = 18.0;
/// The space under the head's tile.
const HEAD_BOTTOM: f32 = 6.0;
/// The space between the tile and the title (`.dlg-head { gap: 14px }`).
const TILE_GAP: f32 = 14.0;
/// The size of the glyph in the tile (`.tile .ic`).
const TILE_GLYPH: f32 = 22.0;
/// The size of the title (`.dlg-head .t`).
const TITLE_SIZE: f32 = 18.0;
/// The space above the body's first line (`.dlg-body { padding: 12px 20px 16px }`).
const BODY_TOP: i8 = 12;
/// The space under the body's last line.
const BODY_BOTTOM: i8 = 16;
/// The space between two blocks of the body (`.dlg-body { gap: 14px }`).
const BODY_GAP: f32 = 14.0;
/// The space above and below the footer's buttons (`.dlg-foot { padding: 12px 20px }`).
const FOOT_PAD_Y: f32 = 12.0;
/// The space between two footer buttons (`.dlg-foot { gap: 8px }`).
const FOOT_GAP: f32 = 8.0;
/// The space the scrim keeps between the card and the window's edge (`.scrim { padding: 20px }`).
const SCRIM_PAD: f32 = 20.0;
/// The least height the body may be squeezed to in a small window.
const BODY_MIN: f32 = 80.0;

/// The tint of the head's icon tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileTone {
    /// The accent colour (`.tile`).
    Accent,
    /// The warning colour (`.tile.warning`), for a question about something that cannot be undone.
    Warning,
}

/// What an overlay card shows.
#[derive(Debug, Clone, Copy)]
pub struct OverlayCardSpec<'a> {
    /// Stable `s-…` id of the card.
    pub id: &'a str,
    /// The title in the head, and the card's accessible name.
    pub title: &'a str,
    /// The card's outer width in points, border included.
    pub width: f32,
    /// The glyph of the head's tile.
    pub icon: Icon,
    /// The tint of the tile.
    pub tone: TileTone,
    /// Stable id of the close button at the head's right end; `None` draws no such button (the prompts).
    pub close_id: Option<&'a str>,
    /// Accessible name and tooltip of the close button.
    pub close_label: &'a str,
    /// Whether Escape and a press on the scrim cancel.
    pub dismissable: bool,
    /// AccessKit role (`Dialog` or `AlertDialog`).
    pub role: accesskit::Role,
    /// Whether a control inside asks for the focus on open (then the card itself does not take it).
    pub child_focus: bool,
}

/// What one pass of an overlay card produced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverlayOutcome<B, F> {
    /// What the body returned.
    pub body: B,
    /// What the footer returned.
    pub foot: F,
    /// The close button of the head was pressed.
    pub close: bool,
    /// Escape or a scrim press asked to cancel.
    pub cancelled: bool,
    /// The card was not shown on the previous pass (it just opened).
    pub opened: bool,
}

/// The height of the head: the 18 px above the tile, the tile and the 6 px under it.
fn get_head_height() -> f32 {
    HEAD_TOP + TILE + HEAD_BOTTOM
}

/// The height of the footer bar: a 1 px border, 12 px of padding either side of the 34 px buttons (59 px).
fn get_foot_height() -> f32 {
    BORDER + FOOT_PAD_Y + H_MD + FOOT_PAD_Y
}

/// The most height the body may take in a window `window` high: what the scrim leaves of it less the head, the footer and
/// the card's border, but never less than [`BODY_MIN`].
fn get_body_max_height(window: f32) -> f32 {
    (window - 2.0 * SCRIM_PAD - 2.0 * BORDER - get_head_height() - get_foot_height()).max(BODY_MIN)
}

/// The fill and the glyph colour of the tile.
fn get_tile_colors(theme: &Theme, tone: TileTone) -> (Color32, Color32) {
    let p = theme.palette();
    // `.tile` is the accent over its subtle fill, `.tile.warning` the warning colour at 16 %
    match tone {
        TileTone::Accent => (theme.accent.subtle, theme.accent.start),
        TileTone::Warning => (p.warning.gamma_multiply(0.16), p.warning),
    }
}

/// The look of the card: no inner margin (the head, body and footer pad themselves), the strong border and the large shadow
/// (`--sx-shadow-lg`, lighter on the light theme).
fn get_card_look(theme: &Theme) -> CardLook {
    // The dark theme's shadow is deeper
    let alpha = if theme.is_dark() { 110 } else { 56 };
    CardLook {
        margin: Margin::ZERO,
        border: theme.palette().border_strong,
        shadow: Shadow {
            offset: [0, 16],
            blur: 40,
            spread: 0,
            color: Color32::from_black_alpha(alpha),
        },
    }
}

/// Paints the head's tile and title and, when asked for, the close button; true when the close button was pressed.
fn render_head(ui: &mut Ui, theme: &Theme, spec: &OverlayCardSpec<'_>, width: f32) -> bool {
    let p = theme.palette();
    let (head, _) = ui.allocate_exact_size(Vec2::new(width, get_head_height()), Sense::hover());
    // The tile: 44 px, 20 px from the left and 18 px from the top
    let tile = Rect::from_min_size(head.min + Vec2::new(SIDE, HEAD_TOP), Vec2::splat(TILE));
    let (fill, glyph) = get_tile_colors(theme, spec.tone);
    ui.painter().rect_filled(tile, RADIUS_MD, fill);
    spec.icon
        .image(TILE_GLYPH)
        .tint(glyph)
        .paint_at(ui, Rect::from_center_size(tile.center(), Vec2::splat(TILE_GLYPH)));
    // The title: 14 px after the tile, on the tile's middle line
    ui.painter().text(
        Pos2::new(tile.right() + TILE_GAP, tile.center().y),
        Align2::LEFT_CENTER,
        spec.title,
        FontId::proportional(TITLE_SIZE),
        p.text,
    );
    render_close(ui, theme, spec, tile, head.right())
}

/// The ghost close button at the right end of the head (20 px from the edge, on the tile's middle line); true when pressed.
fn render_close(ui: &mut Ui, theme: &Theme, spec: &OverlayCardSpec<'_>, tile: Rect, right: f32) -> bool {
    // The prompts have no close button
    let Some(id) = spec.close_id else {
        // Nothing to draw, nothing pressed
        return false;
    };
    let button = IconButtonSpec {
        id,
        icon: Icon::X,
        label: spec.close_label,
        shortcut: None,
        variant: ButtonVariant::Picker,
        active: false,
        enabled: true,
    };
    let at = Rect::from_center_size(
        Pos2::new(right - SIDE - H_MD / 2.0, tile.center().y),
        Vec2::splat(H_MD),
    );
    // A child ui places the button without moving the head's cursor (a scope would pull it up to the button's bottom edge)
    let mut child = ui.new_child(UiBuilder::new().max_rect(at));
    icon_button(&mut child, theme, &button).clicked()
}

/// The body: 20 px at the sides, 12 px above and 16 px under, 14 px between blocks; it scrolls when it is taller than `max`.
fn render_body<B>(
    ui: &mut Ui,
    width: f32,
    max: f32,
    opened: bool,
    body: impl FnOnce(&mut Ui, bool) -> B,
) -> B {
    // The scroll area keeps the card inside the window; the frame pads the content and the content runs with the design's gap
    ScrollArea::vertical()
        .max_height(max)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            Frame::new()
                .inner_margin(Margin {
                    left: SIDE as i8,
                    right: SIDE as i8,
                    top: BODY_TOP,
                    bottom: BODY_BOTTOM,
                })
                .show(ui, |ui| {
                    ui.set_width(width - 2.0 * SIDE);
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, BODY_GAP);
                    body(ui, opened)
                })
                .inner
        })
        .inner
}

/// The footer bar: the panel colour with a 1 px line along its top and rounded bottom corners; the buttons are laid out from
/// the right edge towards the left, 8 px apart (the first one added is the right-most).
fn render_foot<F>(
    ui: &mut Ui,
    theme: &Theme,
    width: f32,
    opened: bool,
    foot: impl FnOnce(&mut Ui, bool) -> F,
) -> F {
    let p = theme.palette();
    let (bar, _) = ui.allocate_exact_size(Vec2::new(width, get_foot_height()), Sense::hover());
    // The card's corner radius less its border, at the bottom only
    let corner = (RADIUS_LG - BORDER) as u8;
    ui.painter().rect_filled(
        bar,
        CornerRadius {
            nw: 0,
            ne: 0,
            sw: corner,
            se: corner,
        },
        p.bg_panel,
    );
    ui.painter().rect_filled(
        Rect::from_min_size(bar.min, Vec2::new(width, BORDER)),
        0.0,
        p.border,
    );
    // The buttons live between the line and the padding, 20 px from the sides
    let row = Rect::from_min_max(
        Pos2::new(bar.left() + SIDE, bar.top() + BORDER + FOOT_PAD_Y),
        Pos2::new(bar.right() - SIDE, bar.top() + BORDER + FOOT_PAD_Y + H_MD),
    );
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(row)
            .layout(Layout::right_to_left(Align::Center)),
    );
    child.spacing_mut().item_spacing.x = FOOT_GAP;
    foot(&mut child, opened)
}

/// Draws the card: the head, the body (`body`) and the footer (`foot`, laid out right to left); both closures are told whether the
/// card just opened (to give a default button the focus). Focus moves in on open, Tab stays inside, Escape and a press on the
/// scrim cancel when allowed.
pub fn overlay_card<B, F>(
    ctx: &Context,
    theme: &Theme,
    spec: &OverlayCardSpec<'_>,
    body: impl FnOnce(&mut Ui, bool) -> B,
    foot: impl FnOnce(&mut Ui, bool) -> F,
) -> OverlayOutcome<B, F> {
    let opened = mark_shown(ctx, Id::unique((spec.id, "overlay-shown")));
    // The content is as wide as the card less its two borders
    let width = spec.width - 2.0 * BORDER;
    let dialog = DialogSpec {
        id: spec.id,
        title: spec.title,
        width,
        dismissable: spec.dismissable,
        role: spec.role,
        child_focus: spec.child_focus,
    };
    let max = get_body_max_height(ctx.content_rect().height());
    let shown = show_modal(ctx, theme, &dialog, &get_card_look(theme), |ui| {
        // The head, the body and the footer touch each other: they pad themselves
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let close = render_head(ui, theme, spec, width);
        let body = render_body(ui, width, max, opened, body);
        let foot = render_foot(ui, theme, width, opened, foot);
        (body, foot, close)
    });
    let (body, foot, close) = shown.inner;
    OverlayOutcome {
        body,
        foot,
        close,
        cancelled: shown.cancelled,
        opened,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Accent, Mode};

    /// Covers: [LAY-HIST] The head is 68 px (18 above the 44 px tile, 6 under it) and the footer bar 59 px (a 1 px line, 12 px of
    /// padding either side of the 34 px buttons), as in the design.
    #[test]
    fn head_and_foot_have_the_design_heights() {
        assert_eq!(get_head_height(), 68.0);
        assert_eq!(get_foot_height(), 59.0);
    }

    /// Covers: [LAY-HIST] The body of a tall overlay is capped: in a 700 px window the scrim's 2 x 20, the card's two borders,
    /// the head and the footer leave 700 - 40 - 2 - 68 - 59 = 531 px; a tiny window still leaves 80.
    #[test]
    fn the_body_cap_follows_the_window_height() {
        assert_eq!(get_body_max_height(700.0), 531.0);
        assert_eq!(get_body_max_height(100.0), 80.0);
    }

    /// Covers: [LAY-HIST] The warning tile is the warning colour at 16 % over a transparent fill, the accent tile the accent's subtle
    /// tint; the glyph is the full colour in both.
    #[test]
    fn tiles_follow_their_tone() {
        // The accent tile first, then the warning one
        let theme = Theme::new(Mode::Dark, Accent::default_accent());
        let (fill, glyph) = get_tile_colors(&theme, TileTone::Accent);
        assert_eq!((fill, glyph), (theme.accent.subtle, theme.accent.start));
        let (fill, glyph) = get_tile_colors(&theme, TileTone::Warning);
        assert_eq!(glyph, theme.palette().warning);
        assert_eq!(fill, theme.palette().warning.gamma_multiply(0.16));
    }
}
