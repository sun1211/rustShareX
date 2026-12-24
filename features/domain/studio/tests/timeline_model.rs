//! The timeline as numbers (plan v8 U-32), against `Recordly-analysis.md` lines 113 and 203-205 and `$RL`
//! `docs/timeline-sequence.md`: 8 px at every scale, a drag keeps the length, a separator is one moment.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use serde_json::{Value, json};
use sx_feature_studio::edit::EditOp;
use sx_feature_studio::timeline_model::{
    BlockKind, Drag, Grab, Row, Scale, View, add_op, blocks, drag_op, dragged_span, hit, preview_of, rows,
    span_px,
};
use sx_studio_model::{Clip, Edge, Editor, ZoomRegion};

/// Width of the rows in pixels.
const WIDTH: f64 = 1000.0;

/// Clips from 0 to 8 s and 8 to 16 s, a zoom from 1 to 2 s and one from 4 to 5 s.
fn editor() -> Editor {
    let clip = |id: &str, start_ms: i64, source: i64| Clip {
        id: id.into(),
        start_ms,
        end_ms: start_ms + 8000,
        source_start_ms: Some(source),
        ..Clip::default()
    };
    let zoom = |id: &str, start_ms: i64| ZoomRegion {
        id: id.into(),
        start_ms,
        end_ms: start_ms + 1000,
        ..ZoomRegion::default()
    };
    Editor {
        clips: vec![clip("a", 0, 0), clip("b", 8000, 20_000)],
        zooms: vec![zoom("z1", 1000), zoom("z2", 4000)],
        ..Editor::default()
    }
}

/// The scale at `zoom` with `start_ms` at the left edge.
fn scale(editor: &Editor, zoom: f64, start_ms: f64) -> Scale {
    Scale::new(&editor.clips, 16_000, View { start_ms, zoom }, WIDTH)
}

/// The operation as its command says it.
fn said(op: Option<EditOp>) -> Value {
    serde_json::to_value(op).unwrap()
}

const ZOOMS: Row = Row {
    kind: BlockKind::Zoom,
    track: 0,
};

/// U-U32-1: 7 px from another edge it jumps there, 9 px away it does not, whatever the scale. Covers: [F-RL-TL-09]
#[test]
fn an_edge_snaps_within_eight_pixels_at_every_scale() {
    let editor = editor();
    let all = blocks(&editor);
    let z2 = all.iter().find(|block| block.id == "z2").unwrap().clone();
    // The end of the first zoom is at 2 s, the start of the second one goes there
    for zoom in [1.0, 4.0, 16.0] {
        let scale = scale(&editor, zoom, 1500.0);
        let (from_x, _) = span_px(&z2, &scale);
        let drag = Drag {
            block: z2.clone(),
            grab: Grab::Body,
            from_x,
        };
        let target = scale.x_of(2000, Edge::Start);
        let start = |away: f64| dragged_span(&drag, target + away, &all, &scale);
        assert_eq!((start(7.0), start(-7.0)), ((2000, 3000), (2000, 3000)), "{zoom}");
        // Released again, still a second long
        let (from, to) = start(9.0);
        assert!(from > 2000 && to - from == 1000, "{zoom}: {from} {to}");
    }
}

/// U-U32-2: the other end snaps too, a cut counts as an edge, and the length stays. Covers: [F-RL-TL-09]
#[test]
fn a_moved_block_keeps_its_length() {
    let editor = editor();
    let (all, scale) = (blocks(&editor), scale(&editor, 1.0, 0.0));
    let z2 = all.iter().find(|block| block.id == "z2").unwrap().clone();
    let (left, right) = span_px(&z2, &scale);
    let drag = Drag {
        block: z2,
        grab: Grab::Body,
        from_x: left + 5.0,
    };
    // Its end comes 6 px before the cut
    let by = scale.x_of(8000, Edge::End) - right - 6.0;
    let op = drag_op(&editor, &drag, (drag.from_x + by, Some(ZOOMS)), &all, &scale);
    assert_eq!(
        said(op.clone()),
        json!({ "op": "moveZoom", "id": "z2", "start": 7000 })
    );
    let after = preview_of(&editor, &op.unwrap(), 60_000).unwrap();
    let moved = after.zooms.iter().find(|zoom| zoom.id == "z2").unwrap();
    assert_eq!((moved.start_ms, moved.end_ms), (7000, 8000));
    // Beyond the end it stops there; back where it was nothing is asked
    let far = dragged_span(&drag, 5000.0, &all, &scale);
    assert_eq!(far, (15_000, 16_000));
    assert!(drag_op(&editor, &drag, (drag.from_x, Some(ZOOMS)), &all, &scale).is_none());
}

/// U-U32-3: the gap of a cut is one moment, and both of its sides are apart on the screen. Covers: [F-RL-TL-09]
#[test]
fn everywhere_in_a_separator_is_the_time_of_the_cut() {
    let editor = editor();
    let scale = scale(&editor, 1.0, 0.0);
    let (left, right) = (scale.x_of(8000, Edge::End), scale.x_of(8000, Edge::Start));
    assert_eq!(right - left, 24.0);
    assert_eq!([left, left + 12.0, right].map(|x| scale.time_at(x)), [8000; 3]);
    // A pixel and its time belong together on both sides; the ends of the rows are those of the timeline
    for time in [0, 1234, 7999, 8001, 12_000, 16_000] {
        assert_eq!(scale.time_at(scale.x_of(time, Edge::Start)), time);
    }
    assert_eq!((scale.time_at(-50.0), scale.time_at(5000.0)), (0, 16_000));
}

/// The ends of a block change its length, the middle moves it; a clip goes to a place in the order and can be made longer than the
/// timeline is. Covers: [F-RL-TL-09]
#[test]
fn what_is_held_says_what_changes() {
    let editor = editor();
    let (all, scale) = (blocks(&editor), scale(&editor, 1.0, 0.0));
    let clips = rows(&all)[0];
    let grab = |row: Row, x: f64| {
        let (block, grab) = hit(&all, &scale, row, x)?;
        Some(Drag {
            block: block.clone(),
            grab,
            from_x: x,
        })
    };
    let (left, right) = (scale.x_of(4000, Edge::Start), scale.x_of(5000, Edge::End));
    assert_eq!(grab(ZOOMS, left + 1.0).unwrap().grab, Grab::Edge(Edge::Start));
    assert_eq!(grab(ZOOMS, right - 1.0).unwrap().grab, Grab::Edge(Edge::End));
    assert_eq!(grab(ZOOMS, (left + right) / 2.0).unwrap().grab, Grab::Body);
    assert!(grab(ZOOMS, left - 40.0).is_none());
    // The end of the zoom goes 100 px on: 62.5 px are a second, a little more inside the clip
    let end = grab(ZOOMS, right - 1.0).unwrap();
    let op = said(drag_op(&editor, &end, (right + 99.0, None), &all, &scale));
    assert_eq!((&op["op"], &op["edge"]), (&json!("resizeZoom"), &json!("end")));
    assert!((6500..6700).contains(&op["at"].as_i64().unwrap()), "{op}");
    // The first clip over the second one goes behind it
    let first = grab(clips, 200.0).unwrap();
    let op = drag_op(&editor, &first, (900.0, None), &all, &scale);
    assert_eq!(said(op), json!({ "op": "moveClip", "id": "a", "index": 1 }));
    assert!(drag_op(&editor, &first, (400.0, None), &all, &scale).is_none());
    // 50 px are 800 ms of footage that the timeline does not have yet
    let last = grab(clips, WIDTH - 2.0).unwrap();
    let op = drag_op(&editor, &last, (WIDTH + 48.0, None), &all, &scale).unwrap();
    assert_eq!(
        said(Some(op.clone())),
        json!({ "op": "resizeClip", "id": "b", "edge": "end", "delta": 800 })
    );
    assert_eq!(preview_of(&editor, &op, 60_000).unwrap().clips[1].end_ms, 16_800);
}

/// A click on an empty place offers what the row holds. A caption has the time of the recording under it. Covers: [F-RL-TL-09]
#[test]
fn an_empty_place_offers_a_new_block() {
    let mut editor = editor();
    let all = blocks(&editor);
    let kinds: Vec<BlockKind> = rows(&all).iter().map(|row| row.kind).collect();
    // Sounds are files, their row comes with the first one
    assert_eq!(
        kinds,
        [
            BlockKind::Clip,
            BlockKind::Zoom,
            BlockKind::Speed,
            BlockKind::Annotation,
            BlockKind::Caption
        ]
    );
    let add = |editor: &Editor, kind| said(add_op(editor, Row { kind, track: 0 }, 9000, 16_000));
    assert_eq!(
        add(&editor, BlockKind::Zoom),
        json!({ "op": "addZoom", "at": 9000 })
    );
    assert_eq!(add(&editor, BlockKind::Clip), Value::Null);
    // One second into the second clip, which plays the recording from 20 s
    assert_eq!(add(&editor, BlockKind::Caption)["start"], json!(21_000));
    editor.caption_settings.timeline_quick_add = false;
    assert_eq!(add(&editor, BlockKind::Caption), Value::Null);
}

/// A caption moves with the footage under it, also over a cut and in a fast clip. Covers: [F-RL-TL-09]
#[test]
fn a_moved_caption_keeps_its_length_in_the_recording() {
    let mut editor = editor();
    editor.clips[0].speed = 2.0;
    editor.clips[1].source_start_ms = Some(16_000);
    let id = editor.add_caption(2000, 4000, "one two");
    let (all, scale) = (blocks(&editor), scale(&editor, 1.0, 0.0));
    let block = all.iter().find(|block| block.id == id).unwrap().clone();
    // At double speed it is shown from 1 to 2 s
    assert_eq!((block.start_ms, block.end_ms), (1000, 2000));
    let from_x = scale.x_of(1000, Edge::Start);
    let drag = Drag {
        block,
        grab: Grab::Body,
        from_x,
    };
    // Next to nothing, 2.5 s later on the timeline is 5 s later in the recording
    let op = drag_op(
        &editor,
        &drag,
        (scale.x_of(3500, Edge::Start), None),
        &all,
        &scale,
    );
    assert_eq!(
        said(op),
        json!({ "op": "retimeCaption", "id": id, "start": 7000, "end": 9000 })
    );
}

/// Ctrl and the wheel zoom around the pointer; Shift and the wheel move, never past an end. Covers: [F-RL-TL-09]
#[test]
fn the_view_zooms_around_the_pointer_and_stays_inside() {
    let editor = editor();
    let zoomed = View::default().zoomed(4.0, 0.25, 16_000);
    // The quarter point showed 4 s before and after
    assert_eq!((zoomed.zoom, zoomed.start_ms), (4.0, 3000.0));
    let time = |view: View| Scale::new(&editor.clips, 16_000, view, WIDTH).time_at(250.0);
    assert!((time(View::default()) - time(zoomed)).abs() < 200);
    assert_eq!(zoomed.panned(0.5, 16_000).start_ms, 5000.0);
    assert_eq!(zoomed.panned(-9.0, 16_000).start_ms, 0.0);
    assert_eq!(zoomed.panned(99.0, 16_000).start_ms, 12_000.0);
    // Everything is the widest view, a second the closest
    assert_eq!(zoomed.zoomed(0.01, 0.5, 16_000), View::default());
    assert_eq!(zoomed.zoomed(1000.0, 0.5, 16_000).zoom, 16.0);
}
