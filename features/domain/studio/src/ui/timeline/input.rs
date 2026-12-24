//! What the pointer does on the timeline.

use super::blocks::select;
use super::{TimelineData, TimelineState, seek_to};
use crate::edit::EditOp;
use crate::timeline_model::{Block, Drag, Row, Scale, add_op, drag_op, hit, total_of};
use crate::ui::StudioCmd;
use crate::ui::clips::ClipPath;
use egui::{CursorIcon, Id, Rect, Response, Sense, Ui};
use serde_json::{Value, json};
use sx_studio_model::Selection;

/// The command that runs `op`.
pub(super) fn edit(op: &EditOp) -> StudioCmd {
    StudioCmd::new("studio.edit", serde_json::to_value(op).unwrap_or(Value::Null))
}

/// Ctrl and the wheel, or two fingers, zoom around the pointer; Shift and the wheel, or a sideways wheel, move.
pub(super) fn follow_wheel(ui: &Ui, state: &mut TimelineState, place: Rect, total_ms: i64) {
    let pointer = ui.input(|input| input.pointer.hover_pos());
    // Only over the timeline
    let Some(pointer) = pointer.filter(|at| place.contains(*at) && ui.rect_contains_pointer(place)) else {
        return;
    };
    let (zoom, by) = ui.input(|input| (input.zoom_delta(), input.smooth_scroll_delta.x));
    let share = |x: f32| f64::from(x / place.width().max(1.0));
    // The time under the pointer stays there
    if zoom != 1.0 {
        state.view = state
            .view
            .zoomed(f64::from(zoom), share(pointer.x - place.left()), total_ms);
    }
    // The content goes with the fingers
    if by != 0.0 {
        state.view = state.view.panned(share(-by), total_ms);
    }
}

/// The empty places of a row: a click adds what the row holds, or moves the position where nothing can be added. Answers the change
/// that a click would make now.
pub(super) fn ask_row(
    ui: &Ui,
    data: &TimelineData<'_>,
    row: Row,
    (scale, place): (&Scale, Rect),
    state: &TimelineState,
    out: &mut Vec<StudioCmd>,
) -> Option<(Row, EditOp)> {
    let id = format!("s-stu-row-{:?}-{}", row.kind, row.track).to_lowercase();
    let response = ui.interact(place, Id::unique(&id), Sense::click());
    sx_ui_kit::a11y::annotate(ui.ctx(), &response, &id);
    let x = response.hover_pos().or(response.interact_pointer_pos())?.x - place.left();
    let total = total_of(data.editor, data.source_ms);
    let op = add_op(data.editor, row, scale.time_at(f64::from(x)), total);
    // The selection goes with a click next to every block
    if response.clicked() {
        out.extend(get_row_click(op.as_ref(), scale, x));
    }
    op.filter(|_| response.hovered() && state.drag.is_none())
        .map(|op| (row, op))
}

/// A click next to every block: the new block, or the position with nothing selected.
fn get_row_click(op: Option<&EditOp>, scale: &Scale, x: f32) -> Vec<StudioCmd> {
    // The new block is selected by the command itself
    op.map_or_else(
        || vec![seek_to(scale, x), select(&Selection::default())],
        |op| vec![edit(op)],
    )
}

/// The command that selects a block.
fn pick(block: &Block, add: bool) -> StudioCmd {
    StudioCmd::new(
        "studio.pick",
        json!({ "kind": block.kind, "id": block.id, "add": add }),
    )
}

/// Selecting and taking hold of a block.
pub(super) fn ask_block(
    ui: &Ui,
    all: &[Block],
    block: &Block,
    response: &Response,
    (scale, left): (&Scale, f32),
    state: &mut TimelineState,
    out: &mut Vec<StudioCmd>,
) {
    let x = |at: egui::Pos2| f64::from(at.x - left);
    let row = Row {
        kind: block.kind,
        track: block.track,
    };
    // The pointer shows what would be held
    if let Some(at) = response.hover_pos()
        && let Some((_, grab)) = hit(all, scale, row, x(at))
        && state.drag.is_none()
    {
        ui.set_cursor_icon(super::blocks::get_pointer(grab));
    }
    // A click selects; with Shift a second clip is added to the first
    if response.clicked() {
        out.push(pick(block, ui.input(|input| input.modifiers.shift)));
    }
    // Held where the button went down, not where the drag was recognised
    if response.drag_started()
        && let Some(origin) = ui.input(|input| input.pointer.press_origin())
        && let Some((block, grab)) = hit(all, scale, row, x(origin))
    {
        state.drag = Some(Drag {
            block: block.clone(),
            grab,
            from_x: x(origin),
        });
    }
}

/// The change of the running drag; it becomes a command when the button is released.
pub(super) fn ask_drag(
    ui: &Ui,
    data: &TimelineData<'_>,
    (all, scale): (&[Block], &Scale),
    (left, row_at): (f32, &dyn Fn(f32) -> Option<Row>),
    state: &mut TimelineState,
    out: &mut Vec<StudioCmd>,
) -> Option<EditOp> {
    let drag = state.drag.clone()?;
    let (at, down, stopped) = ui.input(|input| {
        let pointer = &input.pointer;
        (
            pointer.latest_pos(),
            pointer.any_down(),
            input.key_pressed(egui::Key::Escape),
        )
    });
    // Escape puts the block back
    if stopped {
        state.drag = None;
    }
    state.drag.as_ref()?;
    ui.set_cursor_icon(CursorIcon::Grabbing);
    let op = at.and_then(|at| {
        let to = (f64::from(at.x - left), row_at(at.y));
        drag_op(data.editor, &drag, to, all, scale)
    });
    // Still held
    if down {
        return op;
    }
    state.drag = None;
    out.extend(op.as_ref().map(edit));
    op
}

/// A recording that was dragged here from the clips panel is put at the time under the pointer.
pub fn take_clip(ui: &Ui, scale: &Scale, place: Rect) -> Option<StudioCmd> {
    let ctx = ui.ctx();
    let (released, at) = ui.input(|input| (input.pointer.any_released(), input.pointer.interact_pos()));
    // Only where it is let go on the timeline
    let at = at.filter(|at| released && place.contains(*at))?;
    let clip = egui::DragAndDrop::take_payload::<ClipPath>(ctx)?;
    let time = scale.time_at(f64::from(at.x - place.left())).max(0);
    Some(StudioCmd::new(
        "studio.insert",
        json!({ "path": clip.0, "at": time }),
    ))
}
