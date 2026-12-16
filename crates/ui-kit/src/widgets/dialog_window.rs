//! The dialog that fills its own window (the old app's `dialogs.ts` windows: message box, input box, select box, file exists, …):
//! an optional head with its 44 px tile and its text, a padded body that scrolls when it is taller than the window, and an optional
//! footer bar pinned to the window's bottom whose buttons end 20 px from the right edge. It is the [`overlay_card`](super::overlay_card)
//! drawing without the scrim and the card's border: the window is the card. Focus, Tab and Escape are those of [`window_frame`].
//! The head's text wraps (a message box's head holds a whole message) and the head grows with it.

use super::dialog::{mark_shown, window_frame};
use super::overlay_card::{
    HEAD_BOTTOM, HEAD_TOP, SIDE, SUBTITLE_GAP, SUBTITLE_LINE, SUBTITLE_SIZE, TILE_GAP, TILE_GLYPH,
    TITLE_LINE, TITLE_SIZE, TileTone, WINDOW_BODY_MIN, get_foot_height, get_tile_colors, render_body,
    render_foot,
};
use crate::a11y;
use crate::icons::Icon;
use crate::theme::Theme;
use crate::theme::generated::{RADIUS_MD, TILE};
use egui::{Id, Label, RichText, Sense, Ui, Vec2, WidgetInfo, accesskit};

/// The letter spacing of a title (`.dlg-head .t { letter-spacing: -.01em }` of 18 px).
const TITLE_SPACING: f32 = -0.18;

/// The tile at the left of a head.
#[derive(Debug, Clone, Copy)]
pub struct HeadTile<'a> {
    /// The glyph.
    pub icon: Icon,
    /// The tint.
    pub tone: TileTone,
    /// Stable `s-…` id of the tile, when a test or a screen reader looks for it.
    pub id: Option<&'a str>,
    /// Accessible name of the tile.
    pub label: &'a str,
}

/// The head of a dialog window.
#[derive(Debug, Clone, Copy)]
pub struct DialogHead<'a> {
    /// The text: the title, or the whole message of a message box. It wraps.
    pub text: &'a str,
    /// Stable `s-…` id of the text, when a test or a screen reader looks for it.
    pub text_id: Option<&'a str>,
    /// The line under the text (13 px, secondary).
    pub subtitle: Option<&'a str>,
    /// The tile before the text; `None` starts the text at the left padding.
    pub tile: Option<HeadTile<'a>>,
}

/// What a dialog window shows.
#[derive(Debug, Clone, Copy)]
pub struct DialogWindowSpec<'a> {
    /// Stable `s-…` id of the dialog (the window's root node).
    pub id: &'a str,
    /// The dialog's accessible name (the window's title).
    pub title: &'a str,
    /// The head; `None` for a dialog that starts with its body (the input and output boxes).
    pub head: Option<DialogHead<'a>>,
    /// Whether Escape cancels.
    pub dismissable: bool,
    /// Whether the footer band is drawn; the select box has none, its options are in the body.
    pub footer: bool,
}

/// What one pass of a dialog window produced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DialogWindowOutcome<B, F> {
    /// What the body returned.
    pub body: B,
    /// What the footer returned; `None` for a dialog without one.
    pub foot: Option<F>,
    /// Escape asked to cancel.
    pub cancelled: bool,
}

/// The height the footer takes: nothing for a dialog without one.
fn get_footer_height(footer: bool) -> f32 {
    // The select box has no band under its options
    if footer { get_foot_height() } else { 0.0 }
}

/// Paints the 44 px tile of a head with its glyph and publishes it as an image.
fn render_head_tile(ui: &mut Ui, theme: &Theme, tile: &HeadTile<'_>) {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(TILE), Sense::hover());
    let (fill, glyph) = get_tile_colors(theme, tile.tone);
    ui.painter().rect_filled(rect, RADIUS_MD, fill);
    tile.icon.image(TILE_GLYPH).tint(glyph).paint_at(
        ui,
        egui::Rect::from_center_size(rect.center(), Vec2::splat(TILE_GLYPH)),
    );
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Image, true, tile.label));
    // A tile that nobody looks for has no stable id
    tile.id
        .iter()
        .for_each(|id| a11y::annotate(ui.ctx(), &response, id));
}

/// Paints one wrapped text of a head as a real label, so that it is in the accessibility tree under its own text.
fn render_head_label(ui: &mut Ui, text: RichText, plain: &str, id: Option<&str>) {
    let response = ui.add(Label::new(text).selectable(true));
    a11y::set_label(ui.ctx(), &response, plain);
    // The text's own stable id, when it has one
    id.iter().for_each(|id| a11y::annotate(ui.ctx(), &response, id));
}

/// The texts of a head as they are drawn: the title and the subtitle, each with its font, colour and line height.
fn get_head_texts(theme: &Theme, head: &DialogHead<'_>) -> (RichText, Option<RichText>) {
    let p = theme.palette();
    // The title is 18 px / 600 on a 24 px line, its letters drawn a little closer; the subtitle 13 px / 400 in the secondary colour
    let title = RichText::new(head.text)
        .extra_letter_spacing(TITLE_SPACING)
        .font(crate::fonts::font(TITLE_SIZE, 600))
        .color(p.text)
        .line_height(Some(TITLE_LINE));
    let subtitle = head.subtitle.map(|text| {
        RichText::new(text)
            .font(crate::fonts::font(SUBTITLE_SIZE, 400))
            .color(p.text_secondary)
            .line_height(Some(SUBTITLE_LINE))
    });
    (title, subtitle)
}

/// How far down the text column starts so that it is centred on the tile (`.dlg-head { align-items: center }`): nothing when the
/// text is as tall as the tile or taller.
fn get_column_offset(column: f32) -> f32 {
    // A column taller than the tile is the row's height; a shorter one is centred on the tile
    ((TILE - column) / 2.0).max(0.0)
}

/// The height of the text column laid out in `width`: the title (wrapped), and the subtitle with its gap when there is one.
fn measure_head_column(ui: &Ui, texts: &(RichText, Option<RichText>), width: f32) -> f32 {
    let height = |text: &RichText| {
        egui::WidgetText::from(text.clone())
            .into_galley(ui, Some(egui::TextWrapMode::Wrap), width, egui::TextStyle::Body)
            .size()
            .y
    };
    // The subtitle adds its own height and the gap above it
    height(&texts.0) + texts.1.iter().map(|t| SUBTITLE_GAP + height(t)).sum::<f32>()
}

/// The stable id of a subtitle: the title's id with `-title` turned into `-subtitle`; none for a title without such an id.
fn get_subtitle_id(text_id: Option<&str>) -> Option<String> {
    text_id
        .and_then(|id| id.strip_suffix("-title"))
        .map(|stem| format!("{stem}-subtitle"))
}

/// The head: 18 px above, the tile and the text column side by side (the column centred on the tile), 6 px under. The text wraps at
/// the right padding and the head is as tall as the taller of the tile and the text.
fn render_window_head(ui: &mut Ui, theme: &Theme, head: &DialogHead<'_>) {
    let texts = get_head_texts(theme, head);
    ui.add_space(HEAD_TOP);
    ui.horizontal_top(|ui| {
        // The parts touch each other: the head places them itself
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        ui.add_space(SIDE);
        // The tile, then the gap to the text
        head.tile.iter().for_each(|tile| {
            render_head_tile(ui, theme, tile);
            ui.add_space(TILE_GAP);
        });
        // The text column takes what is left up to the right padding, centred on the tile
        let width = (ui.available_width() - SIDE).max(0.0);
        let offset = get_column_offset(measure_head_column(ui, &texts, width));
        ui.vertical(|ui| {
            ui.set_width(width);
            ui.add_space(offset);
            render_head_label(ui, texts.0, head.text, head.text_id);
            // The line under the text, 2 px below it
            // Under a text named `…-title`, the subtitle is named `…-subtitle`
            let subtitle_id = get_subtitle_id(head.text_id);
            texts.1.into_iter().for_each(|text| {
                ui.add_space(SUBTITLE_GAP);
                render_head_label(
                    ui,
                    text,
                    head.subtitle.unwrap_or_default(),
                    subtitle_id.as_deref(),
                );
            });
        });
    });
    ui.add_space(HEAD_BOTTOM);
}

/// The head of a dialog on its own (`.dlg-head`), for a window that lays out its own body under it.
pub fn dialog_head(ui: &mut Ui, theme: &Theme, head: &DialogHead<'_>) {
    // The head spaces its own parts, whatever the page around it does
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        render_window_head(ui, theme, head);
    });
}

/// The height the head takes at least: its 18 + 44 + 6 px, or nothing without a head.
fn get_head_min_height(head: bool) -> f32 {
    // A dialog without a head starts with its body
    if head { HEAD_TOP + TILE + HEAD_BOTTOM } else { 0.0 }
}

/// Draws the dialog in the window `ui` fills: the head (when it has one), the body (`body`) and the footer (`foot`, laid out right to
/// left, see [`footer_buttons`](super::footer_buttons)); both closures are told whether the dialog just opened (to give a default
/// button the focus). The body takes the height the head and the footer leave, so the footer is always on the window's bottom edge.
pub fn dialog_window<B, F>(
    ui: &mut Ui,
    theme: &Theme,
    spec: &DialogWindowSpec<'_>,
    body: impl FnOnce(&mut Ui, bool) -> B,
    foot: impl FnOnce(&mut Ui, bool) -> F,
) -> DialogWindowOutcome<B, F> {
    // Whether the dialog is fresh is read before it draws
    let opened = mark_shown(ui.ctx(), Id::unique((spec.id, "dialog-window-shown")));
    let (width, height) = (ui.available_width(), ui.available_height());
    let framed = window_frame(ui, spec.id, spec.title, spec.dismissable, |ui| {
        // The head, the body and the footer touch each other: they pad themselves
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let top = ui.cursor().top();
        spec.head
            .iter()
            .for_each(|head| render_window_head(ui, theme, head));
        // The body takes what the head (as tall as it came out) and the footer (when there is one) leave
        let head_height = (ui.cursor().top() - top).max(get_head_min_height(spec.head.is_some()));
        let room = (height - head_height - get_footer_height(spec.footer)).max(WINDOW_BODY_MIN);
        let body = render_body(ui, theme, width, (room, true), opened, body);
        // A dialog without a footer draws no band and leaves its closure alone
        let foot = spec
            .footer
            .then(|| render_foot(ui, theme, width, (opened, false), foot));
        // The root node carries the window's rectangle, so a picture can be cropped to it and a test can measure it
        a11y::set_bounds(ui.ctx(), ui.unique_id(), ui.max_rect());
        (body, foot)
    });
    DialogWindowOutcome {
        body: framed.inner.0,
        foot: framed.inner.1,
        cancelled: framed.cancelled,
    }
}
