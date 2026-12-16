//! What the four task windows (S-PIPE-01 After capture, S-PIPE-02 Before upload, S-PIPE-03 After upload, S-UPL-04 Text
//! upload) share: the pane geometry, the head with its icon tile, the footer bar and the preview surface.
//!
//! Original: `AfterCaptureForm`, `AfterUploadForm`, `ClipboardUploadForm` (the arrangement is the new app's design).
//! Ported from: `$TS packages/ui-dom/src/pipeline/{after-capture,before-upload}.tsx`, `upload/after-upload-window.tsx`,
//! `upload/entry-windows.tsx` and the kit CSS of `docs/design/v2/sharex-design.html` (`.dlg-head`, `.dlg-body`,
//! `.dlg-foot`, `.tile`, `.preview`). Decisions are in the `get_*` functions at the top; the `render_*` functions only
//! draw. Every window is drawn in the rectangle of its root `Ui`, so the numbers are window coordinates.

use super::model::PreviewImage;
use super::render::Draw;
use egui::text::LayoutJob;
use egui::{
    Align, Color32, FontId, Label, Layout, Painter, Pos2, Rect, Response, RichText, Sense, Shape, Stroke,
    StrokeKind, Ui, UiBuilder, Vec2,
};
use std::ops::Range;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::theme::generated::{RADIUS_MD, RADIUS_PILL, RADIUS_SM};
use sx_ui_kit::widgets::checker_cells;

/// The side margin of a head, a body and a footer (`padding: … 20px`).
pub(super) const MARGIN: f32 = 20.0;
/// The space between the window's top and the head's content (`.dlg-head { padding: 18px 20px 6px }`).
const HEAD_TOP: f32 = 18.0;
/// The side of the head's icon tile (`--sx-tile`).
const TILE: f32 = 44.0;
/// The space between the tile and the text (`.dlg-head { gap: 14px }`).
const TILE_GAP: f32 = 14.0;
/// The line box of the head's title (`.dlg-head .t { font: 18px / 600; line-height: 24px }`; `RichText::strong` is only a stronger colour, so the weight comes from the font table).
const TITLE_LINE: f32 = 24.0;
/// The space between the title and the subtitle (`.dlg-head .s { margin-top: 2px }`).
const SUBTITLE_GAP: f32 = 2.0;
/// The space the old app's 18 px head title loses between two letters: macOS sets SF text at 18 px with -0.44 px of tracking, which egui's loaded
/// font file does not apply. Measured: "You are attempting to upload a large file." is 331 px wide in the old picture (`s-pipe-05`) and 350 px here without it.
const TITLE_TRACKING: f32 = -0.44;
/// The line box of a subtitle in the proportional font.
const SUBTITLE_LINE: f32 = 18.0;
/// The line box of a subtitle in the monospace font (an inline `.mono` run is taller than its line).
const SUBTITLE_LINE_MONO: f32 = 20.0;
/// The tracking of the 13 px subtitle (SF's table at 13 pt).
const SUBTITLE_TRACKING: f32 = -0.08;
/// The space under the head of a dialog (`.dlg-head` bottom padding).
const HEAD_BOTTOM_DIALOG: f32 = 6.0;
/// The space under a `PanelHead`: the dialog's 6 px and the 8 px of the panel's own gap.
const HEAD_BOTTOM_PANEL: f32 = 14.0;
/// The space between the head and the first line of the body (`.dlg-body` top padding).
pub(super) const BODY_TOP: f32 = 12.0;
/// The space between the body's last line and the footer (`.dlg-body` bottom padding).
pub(super) const BODY_BOTTOM: f32 = 16.0;
/// The space between two blocks of a body (`.dlg-body { gap: 14px }`).
pub(super) const BODY_GAP: f32 = 14.0;
/// The height of the footer bar: a 1 px border, 12 px of padding either side of the 34 px buttons.
const FOOT_HEIGHT: f32 = 59.0;
/// The padding above and below the footer's buttons.
const FOOT_PAD_Y: f32 = 12.0;
/// The height of a footer button.
const FOOT_BUTTON: f32 = 34.0;
/// The space between the side pane and the preview column (`.h.stretch` gap).
const PANE_GAP: f32 = 8.0;
/// The padding of the preview column (`.p16`).
const SURFACE_PAD: f32 = 16.0;
/// How far the size badge is from the preview's corner (`.preview .size { right: 10px; bottom: 10px }`).
const BADGE_OFFSET: f32 = 10.0;
/// The height of the size badge (`.badge`).
const BADGE_HEIGHT: f32 = 22.0;
/// The padding at the sides of the size badge's text (`.badge { padding: 0 9px }`).
const BADGE_PAD: f32 = 9.0;

/// How the head's icon tile is tinted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tone {
    /// The accent colour (`.tile`).
    Accent,
    /// The success colour (`.tile.success`).
    Success,
    /// The warning colour (`.tile.warning`).
    Warning,
}

/// What a head shows.
#[derive(Clone, Copy, Debug)]
pub(super) struct HeadSpec<'a> {
    /// The glyph of the tile.
    pub icon: Icon,
    /// The tint of the tile.
    pub tone: Tone,
    /// The title.
    pub title: &'a str,
    /// The line under it.
    pub subtitle: &'a str,
    /// The subtitle is monospace (a result URL).
    pub mono: bool,
    /// The head is a `PanelHead` (more room under it) and not the plain dialog head.
    pub panel: bool,
}

/// Where the parts of a window go: the side pane, the preview and the lines between them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Panes {
    /// The side pane without its divider: the head, the body and the footer live here.
    pub side: Rect,
    /// The 1 px line along the side pane's right edge.
    pub divider: Rect,
    /// The preview surface.
    pub preview: Rect,
    /// The footer bar of the side pane.
    pub foot: Rect,
}

/// The panes of a window `area` big whose side pane is `side_width` wide, divider included (`SIDE_PANE_STYLE`): the
/// preview column follows after a gap, with 16 px around the surface.
pub(super) fn get_panes(area: Rect, side_width: f32) -> Panes {
    let side = Rect::from_min_max(area.min, Pos2::new(area.left() + side_width - 1.0, area.bottom()));
    Panes {
        side,
        divider: Rect::from_min_max(
            Pos2::new(side.right(), area.top()),
            Pos2::new(side.right() + 1.0, area.bottom()),
        ),
        preview: Rect::from_min_max(
            Pos2::new(
                side.right() + 1.0 + PANE_GAP + SURFACE_PAD,
                area.top() + SURFACE_PAD,
            ),
            Pos2::new(area.right() - SURFACE_PAD, area.bottom() - SURFACE_PAD),
        ),
        foot: get_foot(side),
    }
}

/// The width of the side pane (divider included) of a window `total` wide whose preview column is `column` wide.
pub(super) fn get_side_width(total: f32, column: f32) -> f32 {
    total - column - PANE_GAP
}

/// The footer bar along the bottom of `pane`.
pub(super) fn get_foot(pane: Rect) -> Rect {
    Rect::from_min_max(Pos2::new(pane.left(), pane.bottom() - FOOT_HEIGHT), pane.max)
}

/// The row the footer's buttons live in: inside the bar's border, padding and side margins.
fn get_foot_row(bar: Rect) -> Rect {
    Rect::from_min_max(
        Pos2::new(bar.left() + MARGIN, bar.top() + 1.0 + FOOT_PAD_Y),
        Pos2::new(bar.right() - MARGIN, bar.top() + 1.0 + FOOT_PAD_Y + FOOT_BUTTON),
    )
}

/// The width of the column a body's blocks fill inside `pane`: the pane less its two margins.
pub(super) fn get_body_width(pane: Rect) -> f32 {
    pane.width() - 2.0 * MARGIN
}

/// Where the parts of a head go.
#[derive(Clone, Copy, Debug, PartialEq)]
struct HeadGeometry {
    /// The icon tile.
    tile: Rect,
    /// The column of the title and the subtitle.
    text: Rect,
    /// The bottom of the head: where the body starts, before its own top padding.
    bottom: f32,
}

/// The head's parts for a pane and the height its subtitle needs: the tile and the text column are centred on each
/// other, the taller one starting at the head's top padding.
fn get_head_geometry(pane: Rect, subtitle: f32, panel: bool) -> HeadGeometry {
    let left = pane.left() + MARGIN;
    let text_left = left + TILE + TILE_GAP;
    // A head without a subtitle is the title alone (no gap, no empty line), centred on the tile
    let below_title = if subtitle > 0.0 {
        SUBTITLE_GAP + subtitle
    } else {
        0.0
    };
    let text_height = TITLE_LINE + below_title;
    // The row is as tall as the taller of the two; the shorter one is centred in it
    let row = text_height.max(TILE);
    let text_top = pane.top() + HEAD_TOP + (row - text_height) / 2.0;
    let tile_top = pane.top() + HEAD_TOP + (row - TILE) / 2.0;
    // A `PanelHead` keeps more room under it than the plain dialog head
    let below = if panel {
        HEAD_BOTTOM_PANEL
    } else {
        HEAD_BOTTOM_DIALOG
    };
    HeadGeometry {
        tile: Rect::from_min_size(Pos2::new(left, tile_top), Vec2::splat(TILE)),
        text: Rect::from_min_max(
            Pos2::new(text_left, text_top),
            Pos2::new(
                (pane.right() - MARGIN).max(text_left + 40.0),
                text_top + text_height,
            ),
        ),
        bottom: pane.top() + HEAD_TOP + row + below,
    }
}

/// The line box and the font of a subtitle.
fn get_subtitle_style(mono: bool) -> (f32, FontId) {
    // The monospace run has its own taller line box
    if mono {
        (SUBTITLE_LINE_MONO, FontId::monospace(12.0))
    } else {
        (SUBTITLE_LINE, FontId::proportional(13.0))
    }
}

/// The text of a subtitle laid out in `width` with lines `line` high, the words in `bold` in the bold face.
fn get_subtitle_job(spec: &HeadSpec<'_>, bold: &[String], width: f32, theme: &Theme) -> LayoutJob {
    let (line, font) = get_subtitle_style(spec.mono);
    let mut job = LayoutJob::default();
    job.wrap.max_width = width;
    // One section per run of the same weight
    for (range, strong) in get_emphasis(spec.subtitle, bold) {
        let mut format = egui::TextFormat::simple(font.clone(), theme.palette().text_secondary);
        // `<b>` is the 700 face of the same size
        if strong {
            format.font_id.family = sx_ui_kit::fonts::weight_family(700);
        }
        // Every line has the same box, whatever glyphs it holds
        format.line_height = Some(line);
        format.extra_letter_spacing = get_subtitle_tracking(spec.mono);
        job.append(&spec.subtitle[range], 0.0, format);
    }
    job
}

/// The letter spacing of a subtitle: CoreText, which drew the old windows, tracks SF by -0.08 px at 13 px; the monospace run
/// is not tracked.
fn get_subtitle_tracking(mono: bool) -> f32 {
    // Only the UI face has the tracking
    if mono { 0.0 } else { SUBTITLE_TRACKING }
}

/// Where `values` occur in `text`: runs that cover the whole text, each bold or not (`$TS renderEmphasis`).
fn get_emphasis(text: &str, values: &[String]) -> Vec<(Range<usize>, bool)> {
    // The longest value first, so one that holds another is matched whole
    let mut sorted: Vec<&String> = values.iter().filter(|v| !v.is_empty()).collect();
    sorted.sort_by_key(|v| std::cmp::Reverse(v.len()));
    let mut found: Vec<Range<usize>> = Vec::new();
    // Every match that does not overlap one already taken
    for value in sorted {
        for (at, _) in text.match_indices(value.as_str()) {
            let range = at..at + value.len();
            // A match inside a longer one is bold already
            if found.iter().all(|f| range.end <= f.start || range.start >= f.end) {
                found.push(range);
            }
        }
    }
    found.sort_by_key(|r| r.start);
    let mut runs = Vec::new();
    let mut done = 0;
    // The text between the matches stays regular
    for range in found {
        // Nothing between two matches that touch
        if range.start > done {
            runs.push((done..range.start, false));
        }
        done = range.end;
        runs.push((range, true));
    }
    // What is left after the last match
    if done < text.len() {
        runs.push((done..text.len(), false));
    }
    runs
}

/// The fill and the glyph colour of a tile.
fn get_tile_colors(theme: &Theme, tone: Tone) -> (egui::Color32, egui::Color32) {
    let p = theme.palette();
    // `.tile` is the accent over its subtle fill, `.tile.success` the success colour at 15 %
    match tone {
        Tone::Accent => (theme.accent.subtle, theme.accent.start),
        Tone::Success => (p.success.gamma_multiply(0.15), p.success),
        Tone::Warning => (p.warning.gamma_multiply(0.16), p.warning),
    }
}

/// Paints the icon tile.
fn render_tile(ui: &mut Ui, draw: &Draw<'_>, tile: Rect, spec: &HeadSpec<'_>) {
    let (fill, glyph) = get_tile_colors(draw.theme, spec.tone);
    ui.painter().rect_filled(tile, RADIUS_MD, fill);
    // The glyph is 22 px (`.tile .ic`), in the middle of the tile
    let at = Rect::from_center_size(tile.center(), Vec2::splat(22.0));
    spec.icon.image(22.0).tint(glyph).paint_at(ui, at);
}

/// Draws the head of the pane `pane` (`.dlg-head`): the icon tile, then the title and the subtitle in a column. Returns
/// the y where the head ends.
pub(super) fn render_dlg_head(ui: &mut Ui, draw: &Draw<'_>, pane: Rect, spec: &HeadSpec<'_>) -> f32 {
    render_dlg_head_bold(ui, draw, pane, spec, &[])
}

/// [`render_dlg_head`] with the words in `bold` drawn bold in the subtitle.
pub(super) fn render_dlg_head_bold(
    ui: &mut Ui,
    draw: &Draw<'_>,
    pane: Rect,
    spec: &HeadSpec<'_>,
    bold: &[String],
) -> f32 {
    let width = get_body_width(pane) - TILE - TILE_GAP;
    // Lay the subtitle out first: its height places the tile and the text
    let job = get_subtitle_job(spec, bold, width, draw.theme);
    // No subtitle takes no room
    let height = if spec.subtitle.is_empty() {
        0.0
    } else {
        ui.painter().layout_job(job.clone()).size().y
    };
    let geometry = get_head_geometry(pane, height, spec.panel);
    render_tile(ui, draw, geometry.tile, spec);
    render_head_text(ui, draw, geometry.text, spec, job);
    geometry.bottom
}

/// The title and the subtitle, one under the other in `text`.
fn render_head_text(ui: &mut Ui, draw: &Draw<'_>, text: Rect, spec: &HeadSpec<'_>, subtitle: LayoutJob) {
    let p = draw.theme.palette();
    // One column, the title and the subtitle 2 px apart
    let mut column = ui.new_child(UiBuilder::new().max_rect(text));
    column.spacing_mut().item_spacing.y = SUBTITLE_GAP;
    column.add(
        Label::new(
            RichText::new(spec.title)
                .font(sx_ui_kit::fonts::font(18.0, 600))
                .extra_letter_spacing(TITLE_TRACKING)
                .line_height(Some(TITLE_LINE))
                .color(p.text),
        )
        .wrap(),
    );
    // Only a head that has a subtitle draws its line
    if !spec.subtitle.is_empty() {
        column.add(Label::new(subtitle).wrap());
    }
}

/// Runs `add` in a child of `ui` that has exactly `rect`, top down from its top left corner.
pub(super) fn render_in<R>(ui: &mut Ui, rect: Rect, salt: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(rect)
            .id_salt(salt)
            .layout(Layout::top_down(Align::Min)),
    );
    // Rows inside a block are laid out by their own heights, with no space the theme would add
    child.spacing_mut().item_spacing = Vec2::ZERO;
    add(&mut child)
}

/// Draws the footer bar (`.dlg-foot`) over `bar`: the panel colour, a line along its top, and `add_buttons` laid out
/// from the right edge towards the left with 8 px between the buttons (the first one added is the right-most).
pub(super) fn render_dlg_foot<R>(
    ui: &mut Ui,
    draw: &Draw<'_>,
    bar: Rect,
    add_buttons: impl FnOnce(&mut Ui) -> R,
) -> R {
    let p = draw.theme.palette();
    ui.painter().rect_filled(bar, 0.0, p.bg_panel);
    // The 1 px border along the top edge
    ui.painter()
        .hline(bar.x_range(), bar.top() + 0.5, Stroke::new(1.0, p.border));
    let mut row = ui.new_child(
        UiBuilder::new()
            .max_rect(get_foot_row(bar))
            .layout(Layout::right_to_left(Align::Center)),
    );
    row.spacing_mut().item_spacing.x = 8.0;
    add_buttons(&mut row)
}

/// Paints the 1 px line between the side pane and the preview.
pub(super) fn render_divider(ui: &Ui, draw: &Draw<'_>, divider: Rect) {
    ui.painter()
        .rect_filled(divider, 0.0, draw.theme.palette().border);
}

/// Paints the preview surface: the checkerboard behind a picture, the plain inset without one, in a bordered frame.
fn render_surface_back(painter: &Painter, theme: &Theme, rect: Rect, has_image: bool) {
    let p = theme.palette();
    // `.preview.noimg` has no checkerboard
    let base = if has_image { p.checker_a } else { p.bg_inset };
    painter.rect_filled(rect, RADIUS_SM, base);
    // The darker cells over the base: one shape per cell, none for the cells of the base colour
    let cells: Vec<Shape> = checker_cells(rect.shrink(1.0))
        .into_iter()
        .filter(|(_, second)| *second && has_image)
        .map(|(cell, _)| Shape::rect_filled(cell, 0.0, p.checker_b))
        .collect();
    painter.add(Shape::Vec(cells));
    painter.rect_stroke(rect, RADIUS_SM, Stroke::new(1.0, p.border), StrokeKind::Inside);
}

/// Allocates and paints the preview surface over `rect`; the response senses clicks for the picture's menu.
pub(super) fn render_surface(ui: &mut Ui, draw: &Draw<'_>, rect: Rect, has_image: bool) -> Response {
    render_surface_back(ui.painter(), draw.theme, rect, has_image);
    ui.allocate_rect(rect, Sense::click())
}

/// The pill that holds the size text, in the corner of `surface`: `text` wide plus the pill's padding, 10 px from the
/// right and bottom edges.
fn get_badge(surface: Rect, text: f32) -> Rect {
    let size = Vec2::new(text + 2.0 * BADGE_PAD, BADGE_HEIGHT);
    Rect::from_min_size(
        Pos2::new(
            surface.right() - BADGE_OFFSET - size.x,
            surface.bottom() - BADGE_OFFSET - size.y,
        ),
        size,
    )
}

/// Paints the size badge (`.preview .size`, a `.badge`) in the bottom right corner of `surface`.
pub(super) fn render_size_badge(ui: &mut Ui, surface: Rect, text: &str) {
    // The badge sits on arbitrary pictures, so it is dark with white text in both themes (`rgba(15,16,20,.78)`, `#fff`)
    let fill = Color32::from_rgba_unmultiplied(15, 16, 20, 199);
    let font = FontId::proportional(12.0);
    let width = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), Color32::WHITE)
        .size()
        .x;
    let pill = get_badge(surface, width);
    ui.painter().rect_filled(pill, RADIUS_PILL, fill);
    // The text is centred in the pill; it is a label so the badge has an accessible name
    let mut inside = ui.new_child(
        UiBuilder::new()
            .max_rect(pill)
            .layout(Layout::centered_and_justified(egui::Direction::TopDown)),
    );
    inside.add(Label::new(RichText::new(text).font(font).color(Color32::WHITE)).extend());
}

/// The size text of a picture, when both sides are known.
pub(super) fn get_size_label(image: &PreviewImage) -> Option<String> {
    super::logic::size_text(image.width, image.height)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A window area as the shell opens it.
    fn area(w: f32, h: f32) -> Rect {
        Rect::from_min_size(Pos2::ZERO, Vec2::new(w, h))
    }

    /// Covers: [F3][S-PIPE-01] The panes of the 1040 x 680 After capture window: a 440 px side pane whose divider is at
    /// x 439, the preview at (464, 16) 560 x 648 and the footer bar from y 621 (the Electron picture).
    #[test]
    fn the_panes_of_the_after_capture_window() {
        // The side pane is 440 px with its divider
        let panes = get_panes(area(1040.0, 680.0), 440.0);
        assert_eq!(
            panes.side,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(439.0, 680.0))
        );
        assert_eq!(panes.divider.left(), 439.0);
        assert_eq!(panes.divider.width(), 1.0);
        assert_eq!(
            panes.preview,
            Rect::from_min_max(Pos2::new(464.0, 16.0), Pos2::new(1024.0, 664.0))
        );
        assert_eq!(panes.foot.top(), 621.0);
    }

    /// Covers: [F3][S-PIPE-03] The preview column of the 940 x 580 After upload window is 300 px wide: the side pane
    /// takes the rest less the gap.
    #[test]
    fn the_preview_column_of_the_after_upload_window_is_300_px() {
        let panes = get_panes(area(940.0, 580.0), 940.0 - 300.0 - PANE_GAP);
        assert_eq!(panes.preview.left(), 656.0);
        assert_eq!(panes.preview.width(), 268.0);
        assert_eq!(panes.preview.height(), 548.0);
    }

    /// Covers: [F3] The buttons of a footer are 34 px high, 13 px under the bar's top (border and padding) and end 20 px
    /// before its right edge.
    #[test]
    fn the_footer_row_holds_34_px_buttons_inside_the_padding() {
        // The bar of the 440 px pane, then the row of its buttons
        let bar = get_foot(Rect::from_min_max(Pos2::ZERO, Pos2::new(439.0, 680.0)));
        let row = get_foot_row(bar);
        assert_eq!(row.top(), 634.0);
        assert_eq!(row.height(), 34.0);
        assert_eq!(row.right(), 419.0);
    }

    /// Covers: [F3] The tile is centred on the text column: a taller text starts at the top padding and moves the tile
    /// down, a short one leaves the tile at the top.
    #[test]
    fn the_tile_and_the_text_are_centred_on_each_other() {
        let pane = Rect::from_min_max(Pos2::ZERO, Pos2::new(439.0, 680.0));
        // Two subtitle lines: 24 + 2 + 36 = 62 px of text, so the tile is 9 px lower (Electron: tile top 27)
        let two = get_head_geometry(pane, 36.0, true);
        assert_eq!(two.text.top(), 18.0);
        assert_eq!(two.tile.top(), 27.0);
        assert_eq!(two.bottom, 18.0 + 62.0 + 14.0);
        // One line: the text block is exactly the tile's height
        let one = get_head_geometry(pane, 18.0, false);
        assert_eq!(one.tile.top(), 18.0);
        assert_eq!(one.text.top(), 18.0);
        assert_eq!(one.bottom, 18.0 + 44.0 + 6.0);
        // No subtitle: the text is the 24 px title alone (the 2 px gap belongs to the subtitle line, which is not there) and sits 10 px
        // lower than the tile's top. The old Shorten URL picture (`s-upl-03`) has its title glyphs on rows 32..45, a 24 px line box centred on
        // the 44 px tile (middle y 40); the earlier 26 px block put the title 1 px too high
        let none = get_head_geometry(pane, 0.0, false);
        assert_eq!(none.text.top(), 18.0 + (44.0 - 24.0) / 2.0);
    }

    /// Covers: [UI-S-08-03] The runs cover the whole text; a value inside a longer one is bold once, and an empty value or one
    /// that is not there changes nothing.
    #[test]
    fn emphasis_runs_cover_the_text_without_overlap() {
        let values = [
            "Mock host".to_owned(),
            "Mock host.png".to_owned(),
            String::new(),
            "absent".to_owned(),
        ];
        assert_eq!(
            get_emphasis("Mock host.png to Mock host.", &values),
            vec![(0..13, true), (13..17, false), (17..26, true), (26..27, false)]
        );
        assert_eq!(get_emphasis("plain", &[]), vec![(0..5, false)]);
    }

    /// Covers: [F3] The badge ends 10 px from the corner and is as wide as its text plus 9 px either side.
    #[test]
    fn the_badge_sits_10_px_from_the_corner() {
        let surface = Rect::from_min_max(Pos2::new(464.0, 16.0), Pos2::new(1024.0, 664.0));
        // A 50 px text in the corner of the 560 x 648 preview
        let pill = get_badge(surface, 50.0);
        assert_eq!(pill.right(), 1014.0);
        assert_eq!(pill.bottom(), 654.0);
        assert_eq!(pill.height(), 22.0);
        assert_eq!(pill.width(), 68.0);
    }
}
