//! The timeline as pure numbers (S-STU-11): where a time is in pixels and back, the rows and blocks, what is under the pointer, and
//! the change a drag asks for. Nothing here draws.
//!
//! A cut has no duration but is drawn as a gap, so that both of its sides can be held. Everything on the timeline uses the same
//! mapping as the clips (`$RL` `docs/timeline-sequence.md`).
//!
//! Original: none (deviation X19, plan v8 U-32).

use crate::edit::{EditOp, Recording, apply};
use serde::{Deserialize, Serialize};
use sx_studio_model::{Clip, Edge, Editor, ShownCue, timeline_duration, timeline_to_source, usual_length};

/// Distance in pixels at which a moved edge jumps to another one, at every scale.
pub const SNAP_PX: f64 = 8.0;
/// Width of the gap at a cut in pixels.
pub const GAP_PX: f64 = 24.0;
/// Most of a clip that one gap may take.
const GAP_PART: f64 = 1.0 / 3.0;
/// Width in pixels of the ends of a block that change its length.
const GRIP_PX: f64 = 8.0;
/// Shortest stretch of time that fills the width.
const MIN_VISIBLE_MS: f64 = 1000.0;

/// The kinds of blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BlockKind {
    /// A piece of the recording.
    Clip,
    /// A zoom.
    Zoom,
    /// A change of speed.
    Speed,
    /// A text, picture, arrow or blurred area.
    Annotation,
    /// A caption.
    Caption,
    /// A sound file.
    Audio,
}

/// A block of a row.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Block {
    /// What it is.
    pub kind: BlockKind,
    /// Its name. The pieces of one caption share it.
    pub id: String,
    /// Start on the timeline.
    pub start_ms: i64,
    /// End on the timeline.
    pub end_ms: i64,
    /// Row among the rows of its kind.
    pub track: u32,
}

/// A row of the timeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    /// What it holds.
    pub kind: BlockKind,
    /// Its number among the rows of that kind.
    pub track: u32,
}

/// The part of the timeline that is shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// The time at the left edge.
    pub start_ms: f64,
    /// 1 shows everything, 4 a quarter of it.
    pub zoom: f64,
}

impl Default for View {
    fn default() -> Self {
        Self {
            start_ms: 0.0,
            zoom: 1.0,
        }
    }
}

impl View {
    /// The visible stretch of a timeline of `total_ms`.
    fn visible_ms(&self, total_ms: i64) -> f64 {
        (total_ms.max(1) as f64 / self.zoom).max(1.0)
    }

    /// Inside the timeline.
    fn kept(self, total_ms: i64) -> Self {
        let zoom = self.zoom.clamp(1.0, (total_ms as f64 / MIN_VISIBLE_MS).max(1.0));
        let view = Self { zoom, ..self };
        let last = (total_ms as f64 - view.visible_ms(total_ms)).max(0.0);
        Self {
            start_ms: self.start_ms.clamp(0.0, last),
            zoom,
        }
    }

    /// Closer or wider by `factor`; the time at `share` (0 left, 1 right) of the width stays where it is.
    #[must_use]
    pub fn zoomed(self, factor: f64, share: f64, total_ms: i64) -> Self {
        let held = self.start_ms + share * self.visible_ms(total_ms);
        let zoom = Self {
            zoom: self.zoom * factor,
            ..self
        }
        .kept(total_ms);
        Self {
            start_ms: held - share * zoom.visible_ms(total_ms),
            ..zoom
        }
        .kept(total_ms)
    }

    /// Moved by `share` of the width.
    #[must_use]
    pub fn panned(self, share: f64, total_ms: i64) -> Self {
        Self {
            start_ms: self.start_ms + share * self.visible_ms(total_ms),
            ..self
        }
        .kept(total_ms)
    }
}

/// Where a clip is drawn, in pixels from the left edge of the rows.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Body {
    start_ms: i64,
    end_ms: i64,
    left: f64,
    right: f64,
}

impl Body {
    /// Pixel of a time inside the clip.
    fn x_of(&self, time: f64) -> f64 {
        let length = (self.end_ms - self.start_ms).max(1) as f64;
        self.left + (time - self.start_ms as f64) / length * (self.right - self.left)
    }

    /// Time of a pixel inside the clip.
    fn time_at(&self, x: f64) -> f64 {
        let width = (self.right - self.left).max(f64::MIN_POSITIVE);
        self.start_ms as f64 + (x - self.left) / width * (self.end_ms - self.start_ms) as f64
    }
}

/// Times and pixels of one frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Scale {
    start_ms: f64,
    ms_per_px: f64,
    total_ms: i64,
    bodies: Vec<Body>,
}

impl Scale {
    /// The mapping for `clips` in rows of `width` pixels.
    pub fn new(clips: &[Clip], total_ms: i64, view: View, width: f64) -> Self {
        let view = view.kept(total_ms);
        let ms_per_px = view.visible_ms(total_ms) / width.max(1.0);
        // Positions before the gaps are taken off
        let raw = |time: i64| (time as f64 - view.start_ms) / ms_per_px;
        let last = clips.len().saturating_sub(1);
        let bodies = clips.iter().enumerate().map(|(index, clip)| {
            let (left, right) = (raw(clip.start_ms), raw(clip.end_ms));
            // Half a gap on each side with a neighbour; a short clip keeps a body
            let inset = (GAP_PX / 2.0).min((right - left) * GAP_PART);
            Body {
                start_ms: clip.start_ms,
                end_ms: clip.end_ms,
                // Nothing before the first clip
                left: left + if index > 0 { inset } else { 0.0 },
                // Nothing behind the last clip
                right: right - if index < last { inset } else { 0.0 },
            }
        });
        Self {
            start_ms: view.start_ms,
            ms_per_px,
            total_ms,
            bodies: bodies.collect(),
        }
    }

    /// Milliseconds of one pixel.
    pub fn ms_per_px(&self) -> f64 {
        self.ms_per_px
    }

    /// Length of the timeline.
    pub fn total_ms(&self) -> i64 {
        self.total_ms
    }

    /// The pixel of `time`. A cut has two sides: something that starts there is on the right one, something that ends there on the
    /// left one.
    pub fn x_of(&self, time: i64, side: Edge) -> f64 {
        // At a cut the start belongs to the next clip, the end to the one before
        let inside = |body: &&Body| match side {
            Edge::Start => body.start_ms <= time && time < body.end_ms,
            Edge::End => body.start_ms < time && time <= body.end_ms,
        };
        let touches = |body: &&Body| body.start_ms == time || body.end_ms == time;
        let body = self
            .bodies
            .iter()
            .find(inside)
            .or_else(|| self.bodies.iter().find(touches));
        body.map_or_else(
            || (time as f64 - self.start_ms) / self.ms_per_px,
            |body| body.x_of(time as f64),
        )
    }

    /// The time of a pixel; everywhere in the gap of a cut it is the time of the cut.
    pub fn time_at(&self, x: f64) -> i64 {
        let next = self.bodies.iter().find(|body| x <= body.right);
        let time = next.map_or(self.total_ms as f64, |body| {
            // Left of the body is the gap before it
            body.time_at(x.max(body.left))
        });
        // A timeline without clips has no gaps
        let time = if self.bodies.is_empty() {
            self.start_ms + x * self.ms_per_px
        } else {
            time
        };
        (time.round() as i64).clamp(0, self.total_ms)
    }

    /// The time of a pixel, or the marked time that is close to it.
    pub fn near_mark(&self, x: f64, marks: &[i64]) -> i64 {
        let time = self.time_at(x);
        self.snapped(time, Edge::Start, marks)
            .map_or(time, |(mark, _)| mark)
    }

    /// Moves `time` onto the nearest of `targets` within [`SNAP_PX`]; answers it with its distance in pixels.
    fn snapped(&self, time: i64, side: Edge, targets: &[i64]) -> Option<(i64, f64)> {
        let x = self.x_of(time, side);
        targets
            .iter()
            .map(|target| (*target, (self.x_of(*target, side) - x).abs()))
            .filter(|(_, distance)| *distance <= SNAP_PX)
            .min_by(|one, two| one.1.total_cmp(&two.1))
    }
}

/// All blocks in the order of their kinds.
pub fn blocks(editor: &Editor) -> Vec<Block> {
    let block = |kind, id: &str, start_ms, end_ms, track| Block {
        kind,
        id: id.to_owned(),
        start_ms,
        end_ms,
        track,
    };
    // One row each
    let clips = editor.clips.iter();
    let mut all: Vec<Block> = clips
        .map(|one| block(BlockKind::Clip, &one.id, one.start_ms, one.end_ms, 0))
        .collect();
    let zooms = editor.zooms.iter();
    all.extend(zooms.map(|one| block(BlockKind::Zoom, &one.id, one.start_ms, one.end_ms, 0)));
    let speeds = editor.speeds.iter();
    all.extend(speeds.map(|one| block(BlockKind::Speed, &one.id, one.start_ms, one.end_ms, 0)));
    // Two kinds with rows of their own
    let annotations = editor.annotations.iter();
    all.extend(annotations.map(|one| {
        block(
            BlockKind::Annotation,
            &one.id,
            one.start_ms,
            one.end_ms,
            one.track_index,
        )
    }));
    let captions = editor.shown_captions();
    all.extend(
        captions
            .iter()
            .map(|one| block(BlockKind::Caption, &one.cue, one.start_ms, one.end_ms, 0)),
    );
    let sounds = editor.audio.iter();
    all.extend(sounds.map(|one| {
        block(
            BlockKind::Audio,
            &one.id,
            one.start_ms,
            one.end_ms,
            one.track_index,
        )
    }));
    all
}

/// The rows from the top. Those that something can be added to with a click are there when they are empty.
pub fn rows(blocks: &[Block]) -> Vec<Row> {
    // Kind and the least number of its rows
    let kinds = [
        (BlockKind::Clip, 1),
        (BlockKind::Zoom, 1),
        (BlockKind::Speed, 1),
        (BlockKind::Annotation, 1),
        (BlockKind::Caption, 1),
        (BlockKind::Audio, 0),
    ];
    let used = |kind: BlockKind| {
        let of_kind = blocks.iter().filter(|block| block.kind == kind);
        of_kind.map(|block| block.track + 1).max().unwrap_or(0)
    };
    kinds
        .into_iter()
        .flat_map(|(kind, least)| (0..used(kind).max(least)).map(move |track| Row { kind, track }))
        .collect()
}

/// The part of a block that is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grab {
    /// The middle: it moves.
    Body,
    /// An end: its length changes.
    Edge(Edge),
}

/// The block of `row` under pixel `x` and the part that is held there.
pub fn hit<'a>(blocks: &'a [Block], scale: &Scale, row: Row, x: f64) -> Option<(&'a Block, Grab)> {
    let in_row = blocks
        .iter()
        .filter(|block| (block.kind, block.track) == (row.kind, row.track));
    in_row
        .map(|block| {
            let (left, right) = span_px(block, scale);
            (block, left, right)
        })
        .find(|(_, left, right)| (*left..=*right).contains(&x))
        .map(|(block, left, right)| {
            // A short block keeps a middle
            let grip = GRIP_PX.min((right - left) * GAP_PART);
            // The ends first
            let grab = if x < left + grip {
                Grab::Edge(Edge::Start)
            } else if x > right - grip {
                Grab::Edge(Edge::End)
            } else {
                Grab::Body
            };
            (block, grab)
        })
}

/// The left and right edge of a block in pixels.
pub fn span_px(block: &Block, scale: &Scale) -> (f64, f64) {
    (
        scale.x_of(block.start_ms, Edge::Start),
        scale.x_of(block.end_ms, Edge::End),
    )
}

/// A block that is being moved or resized.
#[derive(Clone, Debug, PartialEq)]
pub struct Drag {
    /// The block as it was.
    pub block: Block,
    /// What is held.
    pub grab: Grab,
    /// The pixel where it was taken.
    pub from_x: f64,
}

/// The start and end that `drag` gives the block with the pointer at `x`. The held edge, or whichever edge of a moved block is nearest,
/// goes to another block's edge or a cut within [`SNAP_PX`]. A moved block keeps its length.
pub fn dragged_span(drag: &Drag, x: f64, blocks: &[Block], scale: &Scale) -> (i64, i64) {
    let Block { start_ms, end_ms, .. } = drag.block;
    let others = blocks
        .iter()
        .filter(|block| (block.kind, &block.id) != (drag.block.kind, &drag.block.id));
    let targets: Vec<i64> = others
        .flat_map(|block| [block.start_ms, block.end_ms])
        .chain([0, scale.total_ms])
        .collect();
    let moved = |time: i64, side: Edge| scale.time_at(scale.x_of(time, side) + x - drag.from_x);
    // One edge or the whole block
    match drag.grab {
        Grab::Edge(side) => {
            // The end that is held
            let time = moved(if side == Edge::Start { start_ms } else { end_ms }, side);
            let time = scale.snapped(time, side, &targets).map_or(time, |(time, _)| time);
            // The other end stays
            if side == Edge::Start {
                (time, end_ms)
            } else {
                (start_ms, time)
            }
        }
        Grab::Body => {
            let length = end_ms - start_ms;
            let start = moved(start_ms, Edge::Start).min(scale.total_ms - length).max(0);
            let first = scale.snapped(start, Edge::Start, &targets);
            let last = scale
                .snapped(start + length, Edge::End, &targets)
                .map(|(time, distance)| (time - length, distance));
            let near = [first, last].into_iter().flatten();
            let start = near
                .min_by(|one, two| one.1.total_cmp(&two.1))
                .map_or(start, |(time, _)| time)
                .max(0);
            (start, start + length)
        }
    }
}

/// How far the held end of a clip goes, in milliseconds. It jumps to the edges of the other kinds of blocks.
fn clip_delta(drag: &Drag, edge: Edge, x: f64, blocks: &[Block], scale: &Scale) -> i64 {
    // The end that is held
    let before = match edge {
        Edge::Start => drag.block.start_ms,
        Edge::End => drag.block.end_ms,
    };
    let time = before + ((x - drag.from_x) * scale.ms_per_px).round() as i64;
    let others = blocks.iter().filter(|block| block.kind != BlockKind::Clip);
    let targets: Vec<i64> = others.flat_map(|block| [block.start_ms, block.end_ms]).collect();
    scale.snapped(time, edge, &targets).map_or(time, |(time, _)| time) - before
}

/// Where in the order a clip held at `x` goes: behind every other clip whose middle is left of the pointer.
fn index_at(id: &str, x: f64, blocks: &[Block], scale: &Scale) -> usize {
    let others = blocks
        .iter()
        .filter(|block| block.kind == BlockKind::Clip && block.id != id);
    others
        .filter(|block| {
            let (left, right) = span_px(block, scale);
            (left + right) / 2.0 < x
        })
        .count()
}

/// The new time of a caption in the recording: it goes as far there as its shown piece goes on the timeline.
fn retimed(editor: &Editor, block: &Block, (start, end): (i64, i64)) -> Option<EditOp> {
    let cue = editor.captions.iter().find(|cue| cue.id == block.id)?;
    let source = |time: i64| timeline_to_source(time, &editor.clips);
    let id = cue.id.clone();
    // Moved: the length in the recording stays, whatever the speed of the clips
    if end - start == block.end_ms - block.start_ms {
        let by = source(start) - source(block.start_ms);
        return Some(EditOp::RetimeCaption {
            id,
            start: cue.start_ms + by,
            end: cue.end_ms + by,
        });
    }
    // The end of a piece may be the end of its clip, where the next moment is footage from somewhere else
    let last = |time: i64| source((time - 1).max(0)) + 1;
    Some(EditOp::RetimeCaption {
        id,
        start: cue.start_ms + source(start) - source(block.start_ms),
        end: cue.end_ms + last(end) - last(block.end_ms),
    })
}

/// The change that `drag` asks for with the pointer at `x` over `row`; `None` when the block would stay as it is.
pub fn drag_op(
    editor: &Editor,
    drag: &Drag,
    (x, row): (f64, Option<Row>),
    blocks: &[Block],
    scale: &Scale,
) -> Option<EditOp> {
    let block = &drag.block;
    let id = block.id.clone();
    // A clip changes its place in the order, not its time
    if (block.kind, drag.grab) == (BlockKind::Clip, Grab::Body) {
        let index = index_at(&id, x, blocks, scale);
        let now = editor.clips.iter().position(|clip| clip.id == id)?;
        // A clip that stays where it is changes nothing
        return (index != now).then_some(EditOp::MoveClip { id, index });
    }
    // The end of a clip goes over footage, which may reach further than the timeline does now
    if let (BlockKind::Clip, Grab::Edge(edge)) = (block.kind, drag.grab) {
        let delta = clip_delta(drag, edge, x, blocks, scale);
        return (delta != 0).then_some(EditOp::ResizeClip { id, edge, delta });
    }
    let (start, end) = dragged_span(drag, x, blocks, scale);
    // Over a row of its own kind it goes to that row
    let track = row.filter(|row| row.kind == block.kind).map(|row| row.track);
    let stays =
        (start, end) == (block.start_ms, block.end_ms) && track.is_none_or(|track| track == block.track);
    // Nothing to do
    if stays {
        return None;
    }
    // A caption keeps its words
    if block.kind == BlockKind::Caption {
        // Its own operation
        return retimed(editor, block, (start, end));
    }
    // An end was moved
    if let Grab::Edge(edge) = drag.grab {
        let at = if edge == Edge::Start { start } else { end };
        return resize_op(block.kind, id, edge, at);
    }
    // The whole block was moved
    match block.kind {
        BlockKind::Zoom => Some(EditOp::MoveZoom { id, start }),
        BlockKind::Speed => Some(EditOp::MoveSpeed { id, start }),
        BlockKind::Annotation => Some(EditOp::MoveAnnotation { id, start, track }),
        BlockKind::Audio => Some(EditOp::MoveAudio { id, start, track }),
        // Answered above
        BlockKind::Clip | BlockKind::Caption => None,
    }
}

/// The change of an end that goes to `at`.
fn resize_op(kind: BlockKind, id: String, edge: Edge, at: i64) -> Option<EditOp> {
    // One operation for each kind
    match kind {
        BlockKind::Zoom => Some(EditOp::ResizeZoom { id, edge, at }),
        BlockKind::Speed => Some(EditOp::ResizeSpeed { id, edge, at }),
        BlockKind::Annotation => Some(EditOp::ResizeAnnotation { id, edge, at }),
        BlockKind::Audio => Some(EditOp::ResizeAudio { id, edge, at }),
        // A clip has neighbours that follow, a caption has times in the recording: both are answered before
        BlockKind::Clip | BlockKind::Caption => None,
    }
}

/// The change that a click on an empty place of `row` asks for; `None` where a click adds nothing.
pub fn add_op(editor: &Editor, row: Row, at: i64, total_ms: i64) -> Option<EditOp> {
    // Clips are cut and sounds are files, neither comes from a click
    match row.kind {
        BlockKind::Clip | BlockKind::Audio => None,
        BlockKind::Zoom => Some(EditOp::AddZoom { at }),
        BlockKind::Speed => Some(EditOp::AddSpeed { at }),
        BlockKind::Annotation => Some(EditOp::AddAnnotation {
            kind: sx_studio_model::AnnotationKind::Text,
            content: String::new(),
            at,
        }),
        BlockKind::Caption => editor
            .caption_settings
            .timeline_quick_add
            .then(|| caption_op(editor, at, total_ms)),
    }
}

/// A caption of the usual length at a time of the timeline, up to the next caption.
pub fn caption_op(editor: &Editor, at: i64, total_ms: i64) -> EditOp {
    let start = timeline_to_source(at, &editor.clips);
    let next = editor
        .captions
        .iter()
        .map(|cue| cue.start_ms)
        .filter(|next| *next > start)
        .min();
    let end = start + usual_length(total_ms);
    EditOp::AddCaption {
        start,
        end: next.map_or(end, |next| end.min(next)),
        text: String::new(),
    }
}

/// The blocks after `op`, to show what a drag or a click will do; `None` when it would be refused.
pub fn preview_of(editor: &Editor, op: &EditOp, source_ms: i64) -> Option<Editor> {
    let mut editor = editor.clone();
    let recording = Recording {
        duration_ms: source_ms,
        samples: &[],
    };
    apply(&mut editor, op.clone(), &recording).ok()?;
    Some(editor)
}

/// Length of the timeline of a recording of `source_ms`.
pub fn total_of(editor: &Editor, source_ms: i64) -> i64 {
    timeline_duration(&editor.clips, source_ms)
}

/// The text of a caption piece.
pub fn caption_text<'a>(shown: &'a [ShownCue], id: &str) -> &'a str {
    shown
        .iter()
        .find(|piece| piece.cue == id)
        .map_or("", |piece| piece.text.as_str())
}
