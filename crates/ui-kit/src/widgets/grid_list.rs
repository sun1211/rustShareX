//! The grid list: a framed, scrolling single-selection list whose rows have three columns, a badge, a name and a value
//! (`.list` with rows of `.badge`, name and value, for example the clipboard formats of the after-upload window).

use super::collections::{ListBoxOut, focus_response, take_list_key};
use super::{get_label_font, logic, look};
use crate::a11y;
use crate::theme::Theme;
use crate::theme::generated::{H_MD, RADIUS_PILL, RADIUS_SM, RADIUS_XS, SPACE_4, SPACE_10};
use egui::text::{LayoutJob, TextWrapping};
use egui::{
    Align2, Color32, FontId, Painter, Pos2, Rect, Response, ScrollArea, Sense, Stroke, StrokeKind, Ui,
    UiBuilder, Vec2, WidgetInfo, accesskit,
};

/// Width of the badge column (`78px`).
const BADGE_COLUMN: f32 = 78.0;
/// Width of the name column.
const NAME_COLUMN: f32 = 149.0;
/// Space around the columns inside a row: before the badge column and between the columns.
const COLUMN_GAP: f32 = SPACE_10;
/// Space between two rows (`.list { gap: 1px }`).
const ROW_GAP: f32 = 1.0;
/// Space between the frame's border and its rows (`.list { padding: 4px }`).
const FRAME_PAD: f32 = SPACE_4;
/// Height of the badge pill (`.badge`).
const BADGE_HEIGHT: f32 = 22.0;
/// The line height of the name (`.li` body line).
const NAME_LINE: f32 = 18.0;

/// One row of a grid list.
#[derive(Debug, Clone, Copy)]
pub struct GridRow<'a> {
    /// Stable `s-…` id.
    pub id: &'a str,
    /// Accessible name: all three cells.
    pub label: &'a str,
    /// First column, in a pill.
    pub badge: &'a str,
    /// Second column.
    pub name: &'a str,
    /// Third column.
    pub value: &'a str,
}

/// A grid list.
#[derive(Debug, Clone, Copy)]
pub struct GridListSpec<'a> {
    /// Stable `s-…` id of the list.
    pub id: &'a str,
    /// Accessible name of the list.
    pub label: &'a str,
    /// The rows.
    pub rows: &'a [GridRow<'a>],
    /// The selected row.
    pub selected: Option<usize>,
    /// Outer height of the frame, as wide as the room there is.
    pub height: f32,
}

/// Where the cells of a row go: the badge's centre, the name's left edge and the value's left edge.
fn get_cells(row: Rect) -> (f32, f32, f32) {
    let badge_left = row.left() + COLUMN_GAP;
    let name_left = badge_left + BADGE_COLUMN + COLUMN_GAP;
    (
        badge_left + BADGE_COLUMN / 2.0,
        name_left,
        name_left + NAME_COLUMN + COLUMN_GAP,
    )
}

/// Whether a row is drawn highlighted: it is the selected one, or the pointer or the focus is on it.
fn is_highlighted(response: &Response, selected: bool) -> bool {
    selected || response.hovered() || response.has_focus()
}

/// The pill of a row's badge: outlined, as wide as its column (`.badge.outline` with `width: 78px`).
fn render_badge(painter: &Painter, theme: &Theme, center: Pos2, text: &str) {
    let p = theme.palette();
    let pill = Rect::from_center_size(center, Vec2::new(BADGE_COLUMN, BADGE_HEIGHT));
    painter.rect_stroke(
        pill,
        RADIUS_PILL,
        Stroke::new(1.0, p.control_border),
        StrokeKind::Inside,
    );
    painter.text(
        center,
        Align2::CENTER_CENTER,
        text,
        crate::fonts::font(12.0, 500),
        p.text_secondary,
    );
}

/// The name of a row in its column: a long one wraps onto a second line (`width: 150px`, 18 px lines).
fn get_name_job(name: &str, color: Color32) -> LayoutJob {
    let mut job = LayoutJob::simple(name.to_owned(), get_label_font(), color, NAME_COLUMN);
    // Every line has the design's line box
    job.sections
        .iter_mut()
        .for_each(|s| s.format.line_height = Some(NAME_LINE));
    job
}

/// The value of a row in 12 px monospace, cut with an ellipsis at `width` (`.mono.small.ellipsis`).
fn get_value_job(value: &str, color: Color32, width: f32) -> LayoutJob {
    let mut job = LayoutJob::simple_singleline(value.to_owned(), FontId::monospace(12.0), color);
    job.wrap = TextWrapping::truncate_at_width(width);
    job
}

/// Draws one row and returns its response.
fn render_row(ui: &mut Ui, theme: &Theme, spec: &GridRow<'_>, selected: bool) -> Response {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, H_MD), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::ListBoxOption, true, spec.label));
    let colors = look::get_row_look(theme, is_highlighted(&response, selected), selected, true);
    let p = theme.palette();
    // The row's own clip keeps a long value inside it
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    painter.rect_filled(rect, RADIUS_XS, colors.fill);
    // The selected row has the accent bar at its left edge (`.li.on::before`)
    painter.rect_filled(get_bar(rect), 2.0, get_bar_color(theme, selected));
    let (badge_x, name_x, value_x) = get_cells(rect);
    let middle = rect.center().y;
    render_badge(&painter, theme, Pos2::new(badge_x, middle), spec.badge);
    // The name and the value, each centred on the row's middle line; the name keeps the text colour when selected
    let name = painter.layout_job(get_name_job(spec.name, p.text));
    painter.galley(Pos2::new(name_x, middle - name.size().y / 2.0), name, p.text);
    let room = rect.right() - COLUMN_GAP - value_x;
    let value = painter.layout_job(get_value_job(spec.value, p.text_secondary, room));
    painter.galley(
        Pos2::new(value_x, middle - value.size().y / 2.0),
        value,
        p.text_secondary,
    );
    a11y::annotate(ui.ctx(), &response, spec.id);
    a11y::set_selected(ui.ctx(), &response, selected);
    response
}

/// Where the selected row's accent bar is: 3 px at the left edge, 7 px short of the top and the bottom.
fn get_bar(row: Rect) -> Rect {
    Rect::from_min_max(
        Pos2::new(row.left(), row.top() + 7.0),
        Pos2::new(row.left() + 3.0, row.bottom() - 7.0),
    )
}

/// The colour of the bar: the accent on the selected row, nothing on the others.
fn get_bar_color(theme: &Theme, selected: bool) -> Color32 {
    // Only the selected row shows it
    if selected {
        theme.accent.start
    } else {
        Color32::TRANSPARENT
    }
}

/// Draws a grid list: click and the arrows, Home and End select, a double click opens. A click puts the focus in the
/// list so the keys work next.
pub fn grid_list(ui: &mut Ui, theme: &Theme, spec: &GridListSpec<'_>) -> ListBoxOut {
    let p = theme.palette();
    // The frame, as wide as the room there is
    let (frame, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), spec.height), Sense::hover());
    ui.painter().rect(
        frame,
        RADIUS_SM,
        p.bg_inset,
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    let inner = frame.shrink(1.0 + FRAME_PAD);
    let mut area = ui.new_child(UiBuilder::new().max_rect(inner).id_salt((spec.id, "frame")));
    let scope = ScrollArea::vertical()
        .id_salt((spec.id, "scroll"))
        .auto_shrink([false, false])
        .show(&mut area, |ui| {
            ui.spacing_mut().item_spacing.y = ROW_GAP;
            ui.scope_builder(
                UiBuilder::new()
                    .sense(Sense::focusable_noninteractive())
                    .accessibility_role(accesskit::Role::ListBox),
                |ui| {
                    a11y::describe_ui(ui, accesskit::Role::ListBox, spec.label, spec.id);
                    spec.rows
                        .iter()
                        .enumerate()
                        .map(|(i, row)| render_row(ui, theme, row, spec.selected == Some(i)))
                        .collect::<Vec<_>>()
                },
            )
        })
        .inner;
    let responses = scope.inner;
    let clicked = responses.iter().position(Response::clicked);
    // The row a double click landed on
    let opened = responses.iter().position(Response::double_clicked);
    // A pointer or assistive click puts the focus in the list so the arrows work next
    if let Some(n) = clicked {
        focus_response(&responses, n);
    }
    let active = scope.response.has_focus() || responses.iter().any(Response::has_focus);
    let key = take_list_key(ui, active);
    // A click wins over a key move
    ListBoxOut {
        selected: clicked.or_else(|| {
            logic::next_index(key, spec.selected, spec.rows.len()).filter(|&n| Some(n) != spec.selected)
        }),
        opened,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F3][S-PIPE-03] The cells of a row that starts at x 25 (the Electron picture): the badge is centred at x
    /// 74, the name starts at x 123 and the value at x 282.
    #[test]
    fn the_cells_of_a_row_are_where_the_electron_picture_has_them() {
        // A row 581 wide from x 25
        let row = Rect::from_min_size(Pos2::new(25.0, 123.0), Vec2::new(581.0, 34.0));
        assert_eq!(get_cells(row), (74.0, 123.0, 282.0));
    }
}
