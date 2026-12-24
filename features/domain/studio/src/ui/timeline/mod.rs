//! The timeline (S-STU-11): the time axis, one row per kind of block, the playhead, dragging with snapping, and a click to add.
//!
//! Original: none (deviation X19, plan v8 U-32).

mod blocks;
mod input;

use super::transport::format_time;
use super::{Look, StudioCmd};
use crate::timeline_model::{
    BlockKind, Drag, Row, Scale, View, blocks as blocks_of, preview_of, rows, total_of,
};
use crate::waveform::Waveforms;
use blocks::{render_block, render_ghost};
use egui::{Align2, FontId, Id, Rect, Sense, Stroke, Ui, UiBuilder, pos2, vec2};
use serde_json::json;
use sx_studio_model::{Edge, Editor, Selection};
use sx_ui_kit::theme::generated::{SPACE_4, SPACE_8};

pub use blocks::get_block_id;

/// Height of the time axis (`$RL` `timelineLayout.ts:1` has 36, its marks need 28).
pub const AXIS: f32 = 28.0;
/// Height of a row (`$RL` `timelineLayout.ts:2`).
pub const ROW: f32 = 32.0;
/// Width of the scroll bar, kept free so that the rows do not change their scale when it appears.
const BAR: f32 = 15.0;
/// Least distance between two times on the axis.
const MARK_PX: f64 = 72.0;
/// Half the width of the flag at a marked time.
const MARK: f32 = 5.0;
/// Font size of the axis.
const AXIS_TEXT: f32 = 10.0;
/// Distances between the times of the axis in milliseconds.
const STEPS: [i64; 13] = [
    100, 200, 500, 1000, 2000, 5000, 10_000, 15_000, 30_000, 60_000, 120_000, 300_000, 600_000,
];

/// What the timeline remembers between two frames.
#[derive(Clone, Debug, Default)]
pub struct TimelineState {
    /// The visible part.
    pub view: View,
    /// The block that is held.
    pub drag: Option<Drag>,
}

/// What the timeline shows.
#[derive(Clone, Copy)]
pub struct TimelineData<'a> {
    /// The project.
    pub editor: &'a Editor,
    /// Length of the recording.
    pub source_ms: i64,
    /// What is selected.
    pub selection: &'a Selection,
    /// The position on the timeline.
    pub position_ms: u64,
    /// The marked times.
    pub marks: &'a [i64],
    /// How loud the added sounds are.
    pub waves: &'a Waveforms,
}

/// The height the timeline of `editor` wants.
pub fn get_wanted_height(editor: &Editor) -> f32 {
    AXIS + rows(&blocks_of(editor)).len() as f32 * ROW + SPACE_8
}

/// The distance between two times on the axis at `ms_per_px`.
fn get_step(ms_per_px: f64) -> i64 {
    let least = MARK_PX * ms_per_px;
    // The first that leaves room for the text; the last one for a timeline of many hours
    STEPS
        .into_iter()
        .find(|step| *step as f64 >= least)
        .unwrap_or(STEPS[STEPS.len() - 1])
}

/// The axis with its times; pressing or dragging on it moves the position.
fn render_axis(
    ui: &mut Ui,
    look: &Look<'_>,
    scale: &Scale,
    marks: &[i64],
    place: Rect,
    out: &mut Vec<StudioCmd>,
) {
    let palette = look.theme.palette();
    let axis = ui.interact(place, Id::unique("s-stu-axis"), Sense::click_and_drag());
    sx_ui_kit::a11y::annotate(ui.ctx(), &axis, "s-stu-axis");
    sx_ui_kit::a11y::set_label(ui.ctx(), &axis, &look.i18n.tr("studio-timeline-axis"));
    let painter = ui.painter().with_clip_rect(place);
    let step = get_step(scale.ms_per_px());
    let (first, last) = (scale.time_at(0.0), scale.time_at(f64::from(place.width())));
    let mut time = first / step * step;
    // A time every step
    while time <= last {
        let x = place.left() + scale.x_of(time, Edge::Start) as f32;
        painter.vline(
            x,
            place.bottom() - SPACE_4..=place.bottom(),
            Stroke::new(1.0, palette.border_strong),
        );
        painter.text(
            pos2(x + SPACE_4, place.center().y),
            Align2::LEFT_CENTER,
            format_time(time.unsigned_abs()),
            FontId::monospace(AXIS_TEXT),
            palette.text_tertiary,
        );
        time += step;
    }
    // The position follows the pointer while the button is down
    let pointer = axis.interact_pointer_pos();
    let at = pointer.filter(|_| axis.clicked() || axis.dragged());
    out.extend(at.map(|at| {
        let time = scale.near_mark(f64::from(at.x - place.left()), marks);
        StudioCmd::new("studio.seek", json!({ "ms": time }))
    }));
    render_marks(ui, look, scale, marks, place);
}

/// A small flag at every marked time.
fn render_marks(ui: &Ui, look: &Look<'_>, scale: &Scale, marks: &[i64], place: Rect) {
    let painter = ui.painter().with_clip_rect(place);
    // Under the playhead, so that a mark at the position does not hide it
    for mark in marks {
        let foot = pos2(
            place.left() + scale.x_of(*mark, Edge::Start) as f32,
            place.bottom(),
        );
        let flag = vec![
            foot,
            foot + vec2(-MARK, -MARK * 1.5),
            foot + vec2(MARK, -MARK * 1.5),
        ];
        painter.add(egui::Shape::convex_polygon(
            flag,
            look.theme.accent.start,
            Stroke::NONE,
        ));
    }
}

/// Moves the position to a pixel of the rows.
fn seek_to(scale: &Scale, x: f32) -> StudioCmd {
    StudioCmd::new("studio.seek", json!({ "ms": scale.time_at(f64::from(x)) }))
}

/// The line at the position.
fn render_playhead(ui: &Ui, look: &Look<'_>, scale: &Scale, position_ms: u64, place: Rect) {
    let time = i64::try_from(position_ms)
        .unwrap_or(i64::MAX)
        .min(scale.total_ms());
    let x = place.left() + scale.x_of(time, Edge::Start) as f32;
    // It may be outside the visible part
    if place.x_range().contains(x) {
        ui.painter()
            .vline(x, place.y_range(), Stroke::new(2.0, look.theme.palette().text));
    }
}

/// The key of the text in an empty row.
fn get_hint(kind: BlockKind) -> &'static str {
    // What a click there adds
    match kind {
        BlockKind::Clip => "studio-timeline-clips",
        BlockKind::Zoom => "studio-timeline-add-zoom",
        BlockKind::Speed => "studio-timeline-add-speed",
        BlockKind::Annotation => "studio-timeline-add-annotation",
        BlockKind::Caption => "studio-timeline-add-caption",
        BlockKind::Audio => "studio-timeline-add-audio",
    }
}

/// The ground of a row, with a text while nothing is in it.
fn render_row(ui: &Ui, look: &Look<'_>, row: Row, is_empty: bool, place: Rect) {
    let palette = look.theme.palette();
    ui.painter()
        .rect_filled(place.shrink2(vec2(0.0, 1.0)), SPACE_4, palette.bg_inset);
    // The ghost of a click covers it
    if is_empty {
        ui.painter().text(
            place.left_center() + vec2(SPACE_8, 0.0),
            Align2::LEFT_CENTER,
            look.i18n.tr(get_hint(row.kind)),
            FontId::proportional(AXIS_TEXT + 1.0),
            palette.text_disabled,
        );
    }
}

/// The rows with their blocks.
fn render_rows(
    ui: &mut Ui,
    look: &Look<'_>,
    data: &TimelineData<'_>,
    state: &mut TimelineState,
    scale: &Scale,
    out: &mut Vec<StudioCmd>,
) {
    let all = blocks_of(data.editor);
    let list = rows(&all);
    let width = ui.available_width() - BAR;
    let (area, _) = ui.allocate_exact_size(vec2(width, list.len() as f32 * ROW), Sense::hover());
    let place = |index: usize| {
        let top = area.top() + index as f32 * ROW;
        Rect::from_min_size(pos2(area.left(), top), vec2(width, ROW))
    };
    let mut pending = None;
    // The grounds are under every block
    for (index, row) in list.iter().enumerate() {
        let is_empty = !all
            .iter()
            .any(|block| (block.kind, block.track) == (row.kind, row.track));
        render_row(ui, look, *row, is_empty, place(index));
        pending = pending.or(input::ask_row(ui, data, *row, (scale, place(index)), state, out));
    }
    let row_at = |y: f32| {
        list.get(((y - area.top()) / ROW).floor().max(0.0) as usize)
            .copied()
    };
    // What the drag would do is shown before the button is released
    let moved = input::ask_drag(ui, data, (&all, scale), (area.left(), &row_at), state, out);
    let after = moved.and_then(|op| preview_of(data.editor, &op, data.source_ms));
    let shown = after.as_ref().unwrap_or(data.editor);
    let new = Scale::new(
        &shown.clips,
        total_of(shown, data.source_ms),
        state.view,
        f64::from(width),
    );
    let captions = shown.shown_captions();
    let drawn = blocks_of(shown);
    // Blocks lie over the rows
    for block in &drawn {
        let row = Row {
            kind: block.kind,
            track: block.track,
        };
        // A row that only exists after the drag has no place yet
        let index = list
            .iter()
            .position(|one| *one == row)
            .unwrap_or(list.len().saturating_sub(1));
        let response = render_block(
            ui,
            look,
            (
                &TimelineData {
                    editor: shown,
                    ..*data
                },
                &captions,
            ),
            block,
            (&new, place(index)),
        );
        input::ask_block(ui, &all, block, &response, (scale, area.left()), state, out);
    }
    // The block that a click would add
    if let Some((row, op)) = pending
        && state.drag.is_none()
    {
        render_ghost(ui, look, data, (&all, &op), (scale, place(get_index(&list, row))));
    }
}

/// Where a row stands in the list.
fn get_index(list: &[Row], row: Row) -> usize {
    list.iter().position(|one| *one == row).unwrap_or(0)
}

/// Draws the timeline and answers what the user asked for.
pub fn render_timeline(
    ui: &mut Ui,
    look: &Look<'_>,
    data: &TimelineData<'_>,
    state: &mut TimelineState,
    place: Rect,
) -> Vec<StudioCmd> {
    let mut out = Vec::new();
    let total = total_of(data.editor, data.source_ms);
    let width = place.width() - BAR;
    // Zooming and scrolling first, so that this frame shows them
    input::follow_wheel(ui, state, place, total);
    let scale = Scale::new(&data.editor.clips, total, state.view, f64::from(width));
    let axis = Rect::from_min_size(place.min, vec2(width, AXIS));
    render_axis(ui, look, &scale, data.marks, axis, &mut out);
    let below = Rect::from_min_max(axis.left_bottom(), place.max);
    ui.scope_builder(UiBuilder::new().max_rect(below).id_salt("s-stu-rows"), |ui| {
        ui.set_clip_rect(below);
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        sx_ui_kit::widgets::classic_scroll_area(ui, look.theme, below.height(), |ui| {
            render_rows(ui, look, data, state, &scale, &mut out);
        });
    });
    out.extend(input::take_clip(ui, &scale, place));
    // The playhead goes over everything
    let lane = Rect::from_min_max(place.min, pos2(axis.right(), place.bottom()));
    render_playhead(ui, look, &scale, data.position_ms, lane);
    out
}
