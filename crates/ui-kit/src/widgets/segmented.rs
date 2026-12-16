//! The segmented control: equal segments in one inset frame, the selected one raised (`.seg.full`).

use super::look;
use crate::a11y;
use crate::icons::Icon;
use crate::theme::Theme;
use crate::theme::generated::{H_MD, H_SM, ICON_MD, RADIUS_SM, RADIUS_XS, SPACE_2, SPACE_6, SPACE_12};
use egui::{Pos2, Rect, Response, Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, accesskit};

/// Space between the frame's border and the first segment: the border and the 2 px of padding.
const FRAME_INSET: f32 = 1.0 + SPACE_2;
/// Space between two segments.
const SEGMENT_GAP: f32 = SPACE_2;

/// One segment.
#[derive(Debug, Clone, Copy)]
pub struct SegmentSpec<'a> {
    /// Stable `s-…` id.
    pub id: &'a str,
    /// Visible text and accessible name.
    pub label: &'a str,
    /// Glyph in front of the label.
    pub icon: Option<Icon>,
    /// Whether it can be selected.
    pub enabled: bool,
}

/// The segments' rectangles inside `frame`: `count` equal columns, each [`H_SM`] high, `SEGMENT_GAP` apart, inside the
/// frame's border and padding.
fn get_segments(frame: Rect, count: usize) -> Vec<Rect> {
    let inner = frame.shrink(FRAME_INSET);
    let gaps = count.saturating_sub(1) as f32;
    // Equal widths share what the gaps leave
    let width = ((inner.width() - gaps * SEGMENT_GAP) / count.max(1) as f32).max(0.0);
    let top = inner.center().y - H_SM / 2.0;
    (0..count)
        .map(|i| {
            let left = inner.left() + i as f32 * (width + SEGMENT_GAP);
            Rect::from_min_size(Pos2::new(left, top), Vec2::new(width, H_SM))
        })
        .collect()
}

/// The left edge of a segment's content (icon, gap, label) centred in `segment`, and the room the icon takes.
fn get_content_left(segment: Rect, label: f32, has_icon: bool) -> (f32, f32) {
    // An icon adds its width and a gap in front of the label
    let icon = if has_icon { ICON_MD + SPACE_6 } else { 0.0 };
    let left = segment.center().x - (icon + label) / 2.0;
    (left, icon)
}

/// What a segmented control is to an assistive tool: the tabs of a view, or one choice of a radio group (the old `.seg` of a
/// tool window, `role="radio" aria-checked`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SegmentRole {
    /// A tab of a tab list.
    Tab,
    /// An option of a radio group.
    Radio,
}

/// The role of the frame around the segments.
fn get_group_role(role: SegmentRole) -> accesskit::Role {
    // A radio's frame is a radio group, a tab's a tab list
    match role {
        SegmentRole::Tab => accesskit::Role::TabList,
        SegmentRole::Radio => accesskit::Role::RadioGroup,
    }
}

/// What one segment publishes: a radio also says whether it is checked.
fn get_segment_info(role: SegmentRole, spec: &SegmentSpec<'_>, selected: bool) -> WidgetInfo {
    // Only the radio form has a checked state
    match role {
        SegmentRole::Tab => WidgetInfo::labeled(accesskit::Role::Tab, spec.enabled, spec.label),
        SegmentRole::Radio => {
            WidgetInfo::selected(accesskit::Role::RadioButton, spec.enabled, selected, spec.label)
        }
    }
}

/// Draws one segment inside `rect` and returns its response.
fn render_segment(
    ui: &mut Ui,
    theme: &Theme,
    rect: Rect,
    (spec, role): (&SegmentSpec<'_>, SegmentRole),
    selected: bool,
) -> Response {
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
    let (rect, response) = child.allocate_exact_size(rect.size(), look::get_sense(spec.enabled));
    response.widget_info(|| get_segment_info(role, spec, selected));
    let colors = look::get_segment_look(theme, selected, look::get_interaction(&response, spec.enabled));
    // The raised fill, then the icon and the label centred
    ui.painter().rect_filled(rect, RADIUS_XS, colors.fill);
    let label =
        ui.painter()
            .layout_no_wrap(spec.label.to_owned(), crate::fonts::font(13.0, 500), colors.text);
    let (left, icon) = get_content_left(rect, label.size().x, spec.icon.is_some());
    spec.icon.iter().for_each(|glyph| {
        let at = Rect::from_center_size(
            Pos2::new(left + ICON_MD / 2.0, rect.center().y),
            Vec2::splat(ICON_MD),
        );
        glyph.image(ICON_MD).tint(colors.text).paint_at(ui, at);
    });
    ui.painter().galley(
        Pos2::new(left + icon, rect.center().y - label.size().y / 2.0),
        label,
        colors.text,
    );
    // Focus ring, selection state and the stable id
    ui.painter().rect_stroke(
        rect,
        RADIUS_XS,
        look::get_focus_stroke(theme, response.has_focus()),
        StrokeKind::Inside,
    );
    a11y::annotate(ui.ctx(), &response, spec.id);
    a11y::set_selected(ui.ctx(), &response, selected);
    response
}

/// Draws a segmented control as wide as the room there is and [`H_MD`] high; a click (or Enter / Space on the focused segment)
/// changes `selected`; there are no arrow keys, as in Electron. Returns whether the selection changed.
pub fn segmented_tabs(
    ui: &mut Ui,
    theme: &Theme,
    id: &str,
    label: &str,
    specs: &[SegmentSpec<'_>],
    selected: &mut usize,
) -> bool {
    let before = *selected;
    let p = theme.palette();
    // The frame takes the width of the room, then the segments are laid out inside it
    let (frame, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), H_MD), egui::Sense::hover());
    ui.painter().rect(
        frame,
        RADIUS_SM,
        p.bg_inset,
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    let responses = ui
        .scope_builder(UiBuilder::new().max_rect(frame), |ui| {
            a11y::describe_ui(ui, accesskit::Role::TabList, label, id);
            get_segments(frame, specs.len())
                .into_iter()
                .zip(specs)
                .enumerate()
                .map(|(i, (rect, spec))| {
                    render_segment(ui, theme, rect, (spec, SegmentRole::Tab), i == before)
                })
                .collect::<Vec<_>>()
        })
        .inner;
    // A click selects the clicked segment (disabled ones never report clicks)
    for (i, response) in responses.iter().enumerate() {
        // Only a click on this segment moves the selection
        if response.clicked() {
            *selected = i;
        }
    }
    // Electron's `.seg` is a row of buttons: Enter and Space press the focused one, arrow keys do nothing
    *selected != before
}

/// The width of each segment of a control as wide as its content: `.seg > span { padding: 0 12px; gap: 6px }` around the icon
/// and the label.
fn get_fit_widths(label_widths: &[f32], icons: &[bool]) -> Vec<f32> {
    label_widths
        .iter()
        .zip(icons)
        // 12 px padding each side of the label, plus the icon and its 6 px gap when the segment has one
        .map(|(label, has_icon)| 2.0 * SPACE_12 + label + if *has_icon { ICON_MD + SPACE_6 } else { 0.0 })
        .collect()
}

/// The segments' rectangles inside `frame` when each is as wide as its content (`widths`), `SEGMENT_GAP` apart.
fn get_fit_segments(frame: Rect, widths: &[f32]) -> Vec<Rect> {
    let inner = frame.shrink(FRAME_INSET);
    let top = inner.center().y - H_SM / 2.0;
    let mut left = inner.left();
    // Each segment starts where the last one and its gap end
    widths
        .iter()
        .map(|width| {
            let rect = Rect::from_min_size(Pos2::new(left, top), Vec2::new(*width, H_SM));
            left += width + SEGMENT_GAP;
            rect
        })
        .collect()
}

/// A segmented control as wide as its segments need (`.seg`, inline), [`H_MD`] high; the selection moves on a click. Returns
/// whether it changed.
pub fn segmented_fit(
    ui: &mut Ui,
    theme: &Theme,
    id: &str,
    label: &str,
    specs: &[SegmentSpec<'_>],
    selected: &mut usize,
) -> bool {
    // The frame is only as wide as its segments
    render_fit(ui, theme, (id, label), specs, selected, (0.0, SegmentRole::Tab))
}

/// A [`segmented_fit`] that is a radio group: a choice of the tool windows (`.seg`), each option checked or not.
pub fn segmented_choice(
    ui: &mut Ui,
    theme: &Theme,
    id: &str,
    label: &str,
    specs: &[SegmentSpec<'_>],
    selected: &mut usize,
) -> bool {
    render_fit(ui, theme, (id, label), specs, selected, (0.0, SegmentRole::Radio))
}

/// A [`segmented_fit`] whose frame takes the whole width (`.seg` stretched by a column): the segments stay as wide as their text,
/// at the left.
pub fn segmented_bar(
    ui: &mut Ui,
    theme: &Theme,
    id: &str,
    label: &str,
    specs: &[SegmentSpec<'_>],
    selected: &mut usize,
) -> bool {
    let width = ui.available_width();
    render_fit(ui, theme, (id, label), specs, selected, (width, SegmentRole::Tab))
}

/// Draws the segments at their natural widths in a frame at least `min_width` wide; returns whether the selection moved.
fn render_fit(
    ui: &mut Ui,
    theme: &Theme,
    (id, label): (&str, &str),
    specs: &[SegmentSpec<'_>],
    selected: &mut usize,
    (min_width, role): (f32, SegmentRole),
) -> bool {
    let before = *selected;
    let p = theme.palette();
    // The width of each label in the font a segment draws it in
    let label_widths: Vec<f32> = specs
        .iter()
        .map(|spec| {
            ui.painter()
                .layout_no_wrap(
                    spec.label.to_owned(),
                    crate::fonts::font(13.0, 500),
                    egui::Color32::PLACEHOLDER,
                )
                .size()
                .x
        })
        .collect();
    let icons: Vec<bool> = specs.iter().map(|spec| spec.icon.is_some()).collect();
    let widths = get_fit_widths(&label_widths, &icons);
    // The frame: the segments, the gaps between them and the border and padding around
    let gaps = specs.len().saturating_sub(1) as f32 * SEGMENT_GAP;
    let total = widths.iter().sum::<f32>() + gaps + 2.0 * FRAME_INSET;
    let (frame, _) = ui.allocate_exact_size(Vec2::new(total.max(min_width), H_MD), egui::Sense::hover());
    ui.painter().rect(
        frame,
        RADIUS_SM,
        p.bg_inset,
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    let responses = ui
        .scope_builder(UiBuilder::new().max_rect(frame), |ui| {
            a11y::describe_ui(ui, get_group_role(role), label, id);
            get_fit_segments(frame, &widths)
                .into_iter()
                .zip(specs)
                .enumerate()
                .map(|(i, (rect, spec))| render_segment(ui, theme, rect, (spec, role), i == before))
                .collect::<Vec<_>>()
        })
        .inner;
    // A click selects the clicked segment
    for (i, response) in responses.iter().enumerate() {
        // Only a click on this segment moves the selection
        if response.clicked() {
            *selected = i;
        }
    }
    *selected != before
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F3][S-PIPE-01] A 400 x 34 frame holds three 130 x 28 segments 2 px apart, 3 px from the frame's edge
    /// (the Electron picture: segments at x 23, 155 and 287, y 109).
    #[test]
    fn three_segments_share_a_400_px_frame() {
        let frame = Rect::from_min_size(Pos2::new(20.0, 106.0), Vec2::new(400.0, 34.0));
        let segments = get_segments(frame, 3);
        assert_eq!(segments.len(), 3);
        // Left edges, top and height as measured on the Electron picture (within a pixel)
        for (segment, want) in segments.iter().zip([23.0, 155.0, 287.0]) {
            assert!((segment.left() - want).abs() <= 1.0, "{segment:?} vs {want}");
            assert!((segment.top() - 109.0).abs() <= 0.5, "{segment:?}");
            assert!((segment.height() - 28.0).abs() <= 0.5, "{segment:?}");
            assert!((segment.width() - 130.0).abs() <= 1.0, "{segment:?}");
        }
    }

    /// Covers: [F3] The content of a segment is centred as a whole: the icon, its gap and the label.
    #[test]
    fn the_icon_and_the_label_are_centred_together() {
        let segment = Rect::from_min_size(Pos2::ZERO, Vec2::new(100.0, 28.0));
        // 40 px label: with an icon the whole is 62 wide, so it starts 19 px from the left
        assert_eq!(get_content_left(segment, 40.0, true), (19.0, 22.0));
        // Without an icon the label alone is centred
        assert_eq!(get_content_left(segment, 40.0, false), (30.0, 0.0));
    }
}
