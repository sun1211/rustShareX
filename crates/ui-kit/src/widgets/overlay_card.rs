//! The overlay card of the design (`.overlay-card` with `.dlg-head`, `.dlg-body` and `.dlg-foot`): a modal card on the scrim
//! with an icon tile and a title at the top, a padded body that scrolls when it is taller than the window, and a footer bar
//! whose buttons end at the right edge. The history windows draw their statistics, import, settings, edit-item and prompt
//! overlays with it. The geometry is the CSS of `docs/design/v2/sharex-design.html`; the decisions are in the `get_*`
//! functions, the `render_*` functions only draw.

use super::dialog::{CardLook, DialogSpec, mark_shown, show_modal};
use super::surfaces::classic_scroll;
use super::{ButtonVariant, IconButtonSpec, icon_button};
use crate::icons::Icon;
use crate::theme::Theme;
use crate::theme::generated::{H_MD, RADIUS_LG, RADIUS_MD, TILE};
use egui::{
    Align, Color32, Context, CornerRadius, Frame, Id, Layout, Margin, Pos2, Rect, Sense, Ui, UiBuilder, Vec2,
    accesskit,
};

/// The card's own border, outside its content.
const BORDER: f32 = 1.0;
/// The side padding of the head, the body and the footer (`padding: … 20px`).
pub(super) const SIDE: f32 = 20.0;
/// The space above the head's tile (`.dlg-head { padding: 18px 20px 6px }`).
pub(super) const HEAD_TOP: f32 = 18.0;
/// The space under the head's tile.
pub(super) const HEAD_BOTTOM: f32 = 6.0;
/// The space between the tile and the title (`.dlg-head { gap: 14px }`).
pub(super) const TILE_GAP: f32 = 14.0;
/// The size of the glyph in the tile (`.tile .ic`).
pub(super) const TILE_GLYPH: f32 = 22.0;
/// The size of the title (`.dlg-head .t`).
pub(super) const TITLE_SIZE: f32 = 18.0;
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
pub(super) const BODY_MIN: f32 = 80.0;
/// The least a window's body takes: its own padding, 12 px above and 16 px under (`.dlg-body { flex: 1; min-height: 0 }` shrinks to
/// its padding when the head and the footer need the room).
pub(super) const WINDOW_BODY_MIN: f32 = (BODY_TOP + BODY_BOTTOM) as f32;

/// The tint of the head's icon tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileTone {
    /// The accent colour (`.tile`).
    Accent,
    /// The success colour (`.tile.success`).
    Success,
    /// The warning colour (`.tile.warning`), for a question about something that cannot be undone.
    Warning,
    /// The error colour (`.tile.error`).
    Error,
    /// A neutral grey (`.tile.neutral`).
    Neutral,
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
    /// The line under the title (`.dlg-head .s`: 13 px, secondary); `None` draws the title alone.
    pub subtitle: Option<&'a str>,
    /// Whether the head (tile, title and subtitle) is drawn; the operation dialogs of the editor have none.
    pub head: bool,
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

/// The height of the tile's box in the head: one pixel more than the 44 px tile painted in it. The old pictures measure a head of 69 px with its border
/// (`s-set-02a`, `-02b`, `-02d`: the first body row sits 1 px lower than 18 + 44 + 6 would put it), and the tile centred in a taller text column
/// keeps the same offset (`-02c`).
const HEAD_ROW: f32 = TILE + 1.0;

/// The height of the head: the 18 px above the tile's box, the box and the 6 px under it.
pub(super) fn get_head_height() -> f32 {
    HEAD_TOP + HEAD_ROW + HEAD_BOTTOM
}

/// The height the head takes in a card: none when the card has no head.
fn get_card_head_height(head: bool) -> f32 {
    // The editor's operation dialogs start straight with the body
    if head { get_head_height() } else { 0.0 }
}

/// The height of the footer bar: a 1 px border, 12 px of padding either side of the 34 px buttons (59 px).
pub(super) fn get_foot_height() -> f32 {
    BORDER + FOOT_PAD_Y + H_MD + FOOT_PAD_Y
}

/// The share of the window a card may take (`.overlay-card { max-height: 90vh }`).
const CARD_SHARE: f32 = 0.9;

/// The most height the body may take in a window `window` high: what the card may take of it (90 %, and never more than the
/// scrim leaves) less the head, the footer (`foot` high, 0 for a card without one) and the card's border, but never less than
/// [`BODY_MIN`].
fn get_body_max_height(window: f32, (head, foot): (f32, f32)) -> f32 {
    let card = (window * CARD_SHARE).floor().min(window - 2.0 * SCRIM_PAD);
    (card - 2.0 * BORDER - head - foot).max(BODY_MIN)
}

/// The fill and the glyph colour of the tile (`sharex-design.html:240-246`, `:366`).
pub(super) fn get_tile_colors(theme: &Theme, tone: TileTone) -> (Color32, Color32) {
    let p = theme.palette();
    // `.tile` is the accent over its subtle fill; the status tiles are their colour at 15-16 %; neutral is a grey tile
    match tone {
        TileTone::Accent => (theme.accent.subtle, theme.accent.start),
        TileTone::Success => (p.success.gamma_multiply(0.15), p.success),
        TileTone::Warning => (p.warning.gamma_multiply(0.16), p.warning),
        TileTone::Error => (p.error.gamma_multiply(0.15), p.error),
        TileTone::Neutral => (p.control_pressed, p.text_secondary),
    }
}

/// The look of the card: no inner margin (the head, body and footer pad themselves), the strong border and `--sx-shadow-lg`.
fn get_card_look(theme: &Theme) -> CardLook {
    CardLook {
        margin: Margin::ZERO,
        border: theme.palette().border_strong,
        shadow: crate::shadow::get_frame_shadow(crate::shadow::get_shadow_token(
            theme,
            crate::shadow::Elevation::Lg,
        )),
    }
}

/// Height of the title line (`.dlg-head .t { line-height: 24px }`) and the gap to the subtitle (`.s { margin-top: 2px }`).
pub(super) const TITLE_LINE: f32 = 24.0;
/// The gap between the title and the subtitle.
pub(super) const SUBTITLE_GAP: f32 = 2.0;
/// The size of the subtitle (`.dlg-head .s`).
pub(super) const SUBTITLE_SIZE: f32 = 13.0;
/// The line height of the subtitle: the design's body line (`--sx-text-body-line`), which `.dlg-head .s` inherits.
pub(super) const SUBTITLE_LINE: f32 = 18.0;

/// One text of the head as a real label, so that it is in the accessibility tree; it is cut at the right edge of `at` instead of
/// wrapping, and starts at its left edge (`ui.put` would centre it).
fn render_head_text(ui: &mut Ui, at: Rect, text: egui::RichText) {
    // A child ui places the label without moving the head's cursor
    let mut child = ui.new_child(UiBuilder::new().max_rect(at));
    child.add(egui::Label::new(text).truncate());
}

/// The subtitle as the head draws it.
fn get_subtitle_text(theme: &Theme, text: &str) -> egui::RichText {
    egui::RichText::new(text)
        .font(crate::fonts::font(SUBTITLE_SIZE, 400))
        .color(theme.palette().text_secondary)
        .line_height(Some(SUBTITLE_LINE))
}

/// The width of the head's text column: from the tile's gap to the close button's gap (`.dlg-head` is a flex row with a 14 px gap).
fn get_head_room(width: f32) -> f32 {
    (width - SIDE - TILE - TILE_GAP - TILE_GAP - H_MD - SIDE).max(0.0)
}

/// The height of the head's text column: the title line, and the subtitle (wrapped in the column) 2 px under it.
fn measure_head_column(ui: &Ui, theme: &Theme, spec: &OverlayCardSpec<'_>, width: f32) -> f32 {
    // Without a subtitle the column is the title line
    spec.subtitle.map_or(TITLE_LINE, |text| {
        let lines = egui::WidgetText::from(get_subtitle_text(theme, text))
            .into_galley(
                ui,
                Some(egui::TextWrapMode::Wrap),
                get_head_room(width),
                egui::TextStyle::Body,
            )
            .size()
            .y;
        // The lines are at least the line height of one body line
        TITLE_LINE + SUBTITLE_GAP + lines.max(SUBTITLE_LINE)
    })
}

/// The height of the head: the 18 px above, the row of the tile and the text column, and the 6 px under.
fn get_wrapped_head_height(column: f32) -> f32 {
    HEAD_TOP + get_head_row(column) + HEAD_BOTTOM
}

/// The height of the head's row: a text column as tall as the tile or taller sets it (`s-ed-05`: a one-line subtitle makes the
/// column 44 px and the head 68); a title alone sits in the 45 px box the old pictures measure.
fn get_head_row(column: f32) -> f32 {
    // Only a column shorter than the tile leaves the measured box
    if column >= TILE { column } else { HEAD_ROW }
}

/// Paints the head's tile, title and subtitle and, when asked for, the close button; true when the close button was pressed.
fn render_head(ui: &mut Ui, theme: &Theme, spec: &OverlayCardSpec<'_>, width: f32) -> bool {
    let p = theme.palette();
    // The column of text sets the height; the tile, the column and the close button are centred on each other (`align-items: center`)
    let column = measure_head_column(ui, theme, spec, width);
    let (head, _) = ui.allocate_exact_size(Vec2::new(width, get_wrapped_head_height(column)), Sense::hover());
    let middle = head.top() + HEAD_TOP + get_head_row(column) / 2.0;
    // The tile: 44 px, 20 px from the left
    let tile = Rect::from_center_size(
        Pos2::new(head.left() + SIDE + TILE / 2.0, middle),
        Vec2::splat(TILE),
    );
    let (fill, glyph) = get_tile_colors(theme, spec.tone);
    ui.painter().rect_filled(tile, RADIUS_MD, fill);
    spec.icon
        .image(TILE_GLYPH)
        .tint(glyph)
        .paint_at(ui, Rect::from_center_size(tile.center(), Vec2::splat(TILE_GLYPH)));
    // The text column: 14 px after the tile, as wide as the room up to the close button's side
    let left = tile.right() + TILE_GAP;
    let room = get_head_room(width);
    // The column is centred on the tile
    let title_top = middle - column / 2.0;
    let title_rect = Rect::from_min_size(Pos2::new(left, title_top), Vec2::new(room, TITLE_LINE));
    render_head_text(
        ui,
        title_rect,
        egui::RichText::new(spec.title)
            .font(crate::fonts::font(TITLE_SIZE, 600))
            .color(p.text)
            // The glyphs sit in the middle of the 24 px line (`.dlg-head .t`)
            .line_height(Some(TITLE_LINE)),
    );
    // The subtitle under it, wrapped in the column
    spec.subtitle.iter().for_each(|text| {
        let top = title_top + TITLE_LINE + SUBTITLE_GAP;
        let at = Rect::from_min_max(Pos2::new(left, top), Pos2::new(left + room, title_top + column));
        // A child ui places the wrapped label without moving the head's cursor
        let mut child = ui.new_child(UiBuilder::new().max_rect(at));
        child.add(egui::Label::new(get_subtitle_text(theme, text)));
    });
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

/// The body: 20 px at the sides, 12 px above and 16 px under, 14 px between blocks; it scrolls when it is taller than `max`, with
/// the old windows' classic bar. A
/// card's body shrinks to its content; a window's body (`fill`) takes the whole of `max`, so the footer sits on the window's bottom.
pub(super) fn render_body<B>(
    ui: &mut Ui,
    theme: &Theme,
    width: f32,
    (max, fill): (f32, bool),
    opened: bool,
    body: impl FnOnce(&mut Ui, bool) -> B,
) -> B {
    // The scroll area keeps the card inside the window; the frame pads the content and the content runs with the design's gap
    classic_scroll(ui, theme, max, |area, ui| {
        // egui keeps a scrolling area at least 64 px high; a window's body must be able to shrink to its padding
        let area = area.min_scrolled_height(0.0).auto_shrink([false, !fill]);
        area.show(ui, |ui| {
            Frame::new()
                .inner_margin(Margin {
                    left: SIDE as i8,
                    right: SIDE as i8,
                    top: BODY_TOP,
                    bottom: BODY_BOTTOM,
                })
                .show(ui, |ui| {
                    // The width the bar leaves, less the padding at both sides
                    let room = ui.available_width().min(width - 2.0 * SIDE);
                    ui.set_width(room);
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, BODY_GAP);
                    body(ui, opened)
                })
                .inner
        })
    })
}

/// The footer bar: the panel colour with a 1 px line along its top and rounded bottom corners; the buttons are laid out from
/// the right edge towards the left, 8 px apart (the first one added is the right-most).
pub(super) fn render_foot<F>(
    ui: &mut Ui,
    theme: &Theme,
    width: f32,
    (opened, rounded): (bool, bool),
    foot: impl FnOnce(&mut Ui, bool) -> F,
) -> F {
    let p = theme.palette();
    let (bar, _) = ui.allocate_exact_size(Vec2::new(width, get_foot_height()), Sense::hover());
    // The card's corner radius less its border, at the bottom only; a window's corners are the system's, so the bar is square there
    let corner = if rounded { (RADIUS_LG - BORDER) as u8 } else { 0 };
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

/// The head of a card that has one; a card without a head draws nothing and nothing was pressed.
fn render_card_head(ui: &mut Ui, theme: &Theme, spec: &OverlayCardSpec<'_>, width: f32) -> bool {
    // The editor's operation dialogs have no head
    if spec.head {
        render_head(ui, theme, spec, width)
    } else {
        false
    }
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
    // The footer bar closes the card
    show_card(
        ctx,
        theme,
        spec,
        (body, get_foot_height()),
        |ui, width, opened| render_foot(ui, theme, width, (opened, true), foot),
    )
}

/// [`overlay_card`] with no footer bar (`$TS` `Dialog` without `footer`): the body ends the card.
pub fn overlay_card_plain<B>(
    ctx: &Context,
    theme: &Theme,
    spec: &OverlayCardSpec<'_>,
    body: impl FnOnce(&mut Ui, bool) -> B,
) -> OverlayOutcome<B, ()> {
    show_card(ctx, theme, spec, (body, 0.0), |_, _, _| ())
}

/// The card of [`overlay_card`] and [`overlay_card_plain`]: the head, the body and what `tail` draws under it (`tail_height` high).
fn show_card<B, T>(
    ctx: &Context,
    theme: &Theme,
    spec: &OverlayCardSpec<'_>,
    (body, tail_height): (impl FnOnce(&mut Ui, bool) -> B, f32),
    tail: impl FnOnce(&mut Ui, f32, bool) -> T,
) -> OverlayOutcome<B, T> {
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
    let max = get_body_max_height(
        ctx.content_rect().height(),
        (get_card_head_height(spec.head), tail_height),
    );
    let shown = show_modal(ctx, theme, &dialog, &get_card_look(theme), |ui| {
        // The head, the body and the footer touch each other: they pad themselves
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        // An area offers its content only the size it had on the last frame (400 high on the first), so a card could never
        // grow past it: the room is the whole card at its tallest
        ui.set_max_height(get_card_head_height(spec.head) + max + tail_height);
        let close = render_card_head(ui, theme, spec, width);
        let body = render_body(ui, theme, width, (max, false), opened, body);
        let foot = tail(ui, width, opened);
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

    /// Covers: [LAY-HIST][UI-S-04-12] The head is 69 px (18 above the 45 px box of the 44 px tile, 6 under it: the old pictures `s-set-02a`, `-02b`
    /// and `-02d` measure 1 px more than the CSS's 68) and the footer bar 59 px (a 1 px line, 12 px of padding either side of the 34 px buttons).
    #[test]
    fn head_and_foot_have_the_design_heights() {
        assert_eq!(get_head_height(), 69.0);
        assert_eq!(get_foot_height(), 59.0);
    }

    /// Covers: [LAY-HIST] The body of a tall overlay is capped: in a 700 px window the card takes at most 90 % (`.overlay-card`
    /// `max-height: 90vh`, 630 px), and its two borders, the head and the footer leave 630 - 2 - 69 - 59 = 500 px; a tiny
    /// window still leaves 80.
    #[test]
    fn the_body_cap_follows_the_window_height() {
        assert_eq!(
            get_body_max_height(700.0, (get_head_height(), get_foot_height())),
            500.0
        );
        assert_eq!(
            get_body_max_height(100.0, (get_head_height(), get_foot_height())),
            80.0
        );
        // Without a head the body gets its 68 px too
        assert_eq!(
            get_body_max_height(700.0, (get_card_head_height(false), get_foot_height())),
            569.0
        );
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
