//! Dirty-region support for live editing.
//!
//! Original: none (a rebuild optimisation). Ported from: `$TS .../editor/render/region.ts`. How far each annotation can paint,
//! which part of the picture changed between two annotation lists, and integer pixel rectangles to render. Annotations are
//! compared by value: an annotation with the same id and equal members is unchanged.

use std::collections::HashMap;

use crate::arrow::{PathCommand, arrow_figures};
use crate::behavior::{Env, get_bounds, get_interaction_bounds};
use crate::geometry::{bounds_mid_x, bounds_mid_y, inflate_bounds, rotate_point, union_bounds};
use crate::types::{Annotation, Bounds, Kind, Pt};

/// An integer rectangle in picture pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelRect {
    /// Left.
    pub x: i64,
    /// Top.
    pub y: i64,
    /// Width.
    pub width: i64,
    /// Height.
    pub height: i64,
}

/// Where an annotation paints: a box, the whole picture (the shared spotlight overlay), or nowhere (crop and cut-out).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PaintExtent {
    /// A box.
    Box(Bounds),
    /// The whole picture.
    All,
    /// Nothing.
    None,
}

/// The part of the picture that changed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Region {
    /// A box.
    Box(Bounds),
    /// Everything.
    All,
}

/// Extra pixels around every extent for anti-aliasing and rounding.
pub const AA_MARGIN: f64 = 2.0;

/// A degenerate box at one point.
fn point_box(p: Pt) -> Bounds {
    Bounds {
        left: p.x,
        top: p.y,
        right: p.x,
        bottom: p.y,
    }
}

/// The box of the shape itself, before stroke, rotation and shadow.
fn content_box(a: &Annotation, env: Env<'_>) -> Bounds {
    let mut result = get_interaction_bounds(a, 0.0, env);
    // Arrow heads stick out of the start/end box: take every point of every figure
    if matches!(a.kind, Kind::Arrow { .. }) {
        // Each figure command (and the degenerate dot) adds its points
        for figure in arrow_figures(a) {
            // The degenerate arrow is a 2 px dot
            if let Some(dot) = figure.dot {
                result = union_bounds(&result, &inflate_bounds(&point_box(dot), 2.0, 2.0));
            }
            // Commands carry their end point and, for curves, a control point (the curve stays inside their hull)
            for command in &figure.commands {
                // Each command contributes its points
                match command {
                    // `close` has no point
                    PathCommand::Close => {}
                    PathCommand::Move(p) | PathCommand::Line(p) => {
                        result = union_bounds(&result, &point_box(*p))
                    }
                    // A quadratic segment stays inside the hull of its control point
                    PathCommand::Quad(control, to) => {
                        result = union_bounds(&result, &point_box(*to));
                        result = union_bounds(&result, &point_box(*control));
                    }
                }
            }
        }
    }
    result
}

/// The axis-aligned box of `b` rotated by `angle` degrees around `(cx, cy)`.
fn rotated_box(b: &Bounds, angle: f64, cx: f64, cy: f64) -> Bounds {
    // No rotation: the box itself
    if angle == 0.0 {
        return *b;
    }
    let corners = [
        Pt { x: b.left, y: b.top },
        Pt { x: b.right, y: b.top },
        Pt {
            x: b.right,
            y: b.bottom,
        },
        Pt {
            x: b.left,
            y: b.bottom,
        },
    ]
    .map(|c| rotate_point(c, Pt { x: cx, y: cy }, angle));
    let mut out = point_box(corners[0]);
    // Grow over the other corners
    for c in &corners {
        out = union_bounds(&out, &point_box(*c));
    }
    out
}

/// How far a shadow reaches beyond its content: three sigmas of the blur (sigma = radius / 2) plus the margin.
fn shadow_reach(a: &Annotation) -> f64 {
    (a.shadow_blur_radius.max(0.0) * 1.5).ceil() + AA_MARGIN
}

/// A conservative box of every pixel the annotation itself paints, without its shadow: the shape box (tails and arrow heads
/// included), grown by the stroke (miter joins reach up to twice the width), rotated around the bounds centre.
pub fn annotation_content_extent(a: &Annotation, env: Env<'_>) -> PaintExtent {
    // The spotlight overlay covers the whole picture, crop and cut-out never reach the output
    match &a.kind {
        Kind::Spotlight { .. } => return PaintExtent::All,
        Kind::Crop {} | Kind::CutOut { .. } => return PaintExtent::None,
        Kind::Rectangle { .. }
        | Kind::Ellipse { .. }
        | Kind::Line { .. }
        | Kind::Arrow { .. }
        | Kind::Freehand { .. }
        | Kind::Image { .. }
        | Kind::Cursor { .. }
        | Kind::Emoji { .. }
        | Kind::SmartEraser { .. }
        | Kind::Text { .. }
        | Kind::Number { .. }
        | Kind::SpeechBalloon { .. }
        | Kind::Blur(_)
        | Kind::Pixelate(_)
        | Kind::Highlight(_)
        | Kind::Magnify(_) => {}
    }
    // Step numbers: the renderer may measure the radius with another font than the geometry, so allow half a font size more
    let extra = if let Kind::Number { font_size, .. } = &a.kind {
        font_size / 2.0
    } else {
        0.0
    };
    // A freehand arrow head is up to 2 stroke widths wide on each side of the path, plus its own stroke
    let head_extra = if let Kind::Freehand { arrow_head: true, .. } = &a.kind {
        a.stroke_width * 2.0
    } else {
        0.0
    };
    let grow = a.stroke_width.max(0.0) * 2.0 + extra + head_extra + AA_MARGIN;
    let bounds = get_bounds(a, env);
    // Rotation is around the centre of the plain bounds
    PaintExtent::Box(rotated_box(
        &inflate_bounds(&content_box(a, env), grow, grow),
        a.rotation_angle,
        bounds_mid_x(&bounds),
        bounds_mid_y(&bounds),
    ))
}

/// Adds the drop shadow's reach to a content extent.
fn with_shadow(a: &Annotation, content: PaintExtent) -> PaintExtent {
    // Whole-picture and invisible annotations have no shadow box to add
    let PaintExtent::Box(b) = content else {
        return content;
    };
    // No shadow, no growth
    if !a.shadow_enabled {
        return content;
    }
    let reach = shadow_reach(a);
    let shifted = Bounds {
        left: b.left + a.shadow_offset_x,
        top: b.top + a.shadow_offset_y,
        right: b.right + a.shadow_offset_x,
        bottom: b.bottom + a.shadow_offset_y,
    };
    PaintExtent::Box(union_bounds(&b, &inflate_bounds(&shifted, reach, reach)))
}

/// A conservative box of every pixel the annotation paints, its drop shadow included.
pub fn annotation_paint_extent(a: &Annotation, env: Env<'_>) -> PaintExtent {
    with_shadow(a, annotation_content_extent(a, env))
}

/// The pixels that change when a freehand stroke only gained points at its end (every pointer move while drawing), or `None`
/// when the change is anything else. The smoothed stroke ends with a curve through the second-to-last point and a straight
/// piece to the last one, so new points only reshape the stroke from the old second-to-last point on.
fn freehand_growth(previous: &Annotation, next: &Annotation) -> Option<PaintExtent> {
    // Only an unrotated freehand stroke without an arrow head (rotation turns around the centre of all points, the head
    // turns with the end of the stroke and reaches back a head length)
    let (
        Kind::Freehand {
            points: before,
            arrow_head: false,
            ..
        },
        Kind::Freehand {
            points: after,
            arrow_head: false,
            ..
        },
    ) = (&previous.kind, &next.kind)
    else {
        // Not two freehand strokes
        return None;
    };
    // Rotation moves every pixel
    if next.rotation_angle != 0.0 || previous.rotation_angle != 0.0 {
        return None;
    }
    // Fewer than 3 old points: the whole (tiny) stroke changes shape anyway
    if before.len() < 3 || after.len() <= before.len() {
        return None;
    }
    // The old points must be kept as they were
    if after.get(..before.len()) != Some(before.as_slice()) {
        return None;
    }
    // Nothing else may differ (colour, width, style)
    let (mut a, mut b) = (previous.clone(), next.clone());
    // Compare everything except the path
    for x in [&mut a, &mut b] {
        // Drop the path of freehand strokes
        if let Kind::Freehand { points, .. } = &mut x.kind {
            points.clear();
        }
    }
    // Any other difference means a full repaint
    if a != b {
        // Not an append
        return None;
    }
    // The changed tail: from the old second-to-last point to the new end
    let tail = after.get(before.len() - 2..)?;
    let mut tail_box = point_box(*tail.first()?);
    // Grow over every tail point
    for p in tail {
        tail_box = union_bounds(&tail_box, &point_box(*p));
    }
    // Grown like the content extent: the stroke, its joins and anti-aliasing
    let grow = next.stroke_width.max(0.0) * 2.0 + AA_MARGIN;
    Some(with_shadow(
        next,
        PaintExtent::Box(inflate_bounds(&tail_box, grow, grow)),
    ))
}

/// Adds an extent to an accumulated region; `All` absorbs everything.
fn add_extent(region: Option<Region>, extent: PaintExtent) -> Option<Region> {
    match (region, extent) {
        // Already everything, or nothing painted by this one
        (Some(Region::All), _) | (_, PaintExtent::None) => region,
        // A whole-picture annotation makes the whole picture dirty
        (_, PaintExtent::All) => Some(Region::All),
        (None, PaintExtent::Box(b)) => Some(Region::Box(b)),
        (Some(Region::Box(r)), PaintExtent::Box(b)) => Some(Region::Box(union_bounds(&r, &b))),
    }
}

/// The pixels that change when a spotlight only moved or was resized, or `None` for any other change. The shared overlay
/// darkens everything outside all spotlights with the strongest darkening; while this spotlight keeps its darkening, blur and
/// shape that stays the same everywhere except inside its old and new areas.
fn spotlight_move(previous: &Annotation, next: &Annotation) -> Option<PaintExtent> {
    // Only a spotlight that kept everything but its place and size
    let (
        Kind::Spotlight {
            darken_opacity: d0,
            blur_amount: b0,
            is_ellipse: e0,
            ..
        },
        Kind::Spotlight {
            darken_opacity: d1,
            blur_amount: b1,
            is_ellipse: e1,
            ..
        },
    ) = (&previous.kind, &next.kind)
    else {
        // Not two spotlights
        return None;
    };
    // Darkening and blur feed the whole overlay; the shape decides how the cut-out is drawn
    if d0 != d1 || b0 != b1 || e0 != e1 {
        return None;
    }
    Some(PaintExtent::Box(inflate_bounds(
        &union_bounds(&get_bounds(previous, None), &get_bounds(next, None)),
        AA_MARGIN,
        AA_MARGIN,
    )))
}

/// A change that only repaints part of an annotation's extent (a growing stroke, a moved spotlight), or `None`.
fn local_change(previous: &Annotation, next: &Annotation) -> Option<PaintExtent> {
    freehand_growth(previous, next).or_else(|| spotlight_move(previous, next))
}

/// The order the renderer draws in: ascending z-index, list order for equal z-index.
fn draw_order(list: &[Annotation]) -> Vec<&Annotation> {
    let mut sorted: Vec<&Annotation> = list.iter().collect();
    // A stable sort keeps list order for equal z-index
    sorted.sort_by_key(|a| a.z_index);
    sorted
}

/// The part of the picture that looks different when `next` is drawn instead of `previous` (both over the same base image).
/// Every added, removed or replaced annotation adds its old and new extents, and annotations whose drawing order changed add
/// theirs. Returns `None` when nothing changed and `All` when a spotlight (one overlay over the whole picture) is involved.
pub fn changed_paint_region(previous: &[Annotation], next: &[Annotation], env: Env<'_>) -> Option<Region> {
    let before: HashMap<&str, &Annotation> = previous.iter().map(|a| (a.id.as_str(), a)).collect();
    let after: HashMap<&str, &Annotation> = next.iter().map(|a| (a.id.as_str(), a)).collect();
    let mut region: Option<Region> = None;
    // Changes that repaint only part of an annotation (a growing stroke, a moved spotlight)
    let mut growths: HashMap<&str, PaintExtent> = HashMap::new();
    // Only annotations present in both lists as different values can have changed locally
    for current in next {
        // Remember the part that changed
        if let Some(old) = before.get(current.id.as_str())
            && *old != current
            && let Some(growth) = local_change(old, current)
        {
            growths.insert(current.id.as_str(), growth);
        }
    }
    // 1. Removed or replaced annotations: the area they covered
    for old in previous {
        // Still there, unchanged: nothing from it
        if after.get(old.id.as_str()).is_some_and(|c| *c == old) {
            continue;
        }
        // A local change keeps everything else it painted; step 2 adds the changed part
        if growths.contains_key(old.id.as_str()) {
            continue;
        }
        region = add_extent(region, annotation_paint_extent(old, env));
    }
    // 2. Added or replaced annotations: the area they cover now
    for current in next {
        // Already there, unchanged: nothing from it
        if before.get(current.id.as_str()).is_some_and(|o| *o == current) {
            continue;
        }
        // A local change repaints just its changed part (its old extent was skipped in step 1)
        let extent = growths
            .get(current.id.as_str())
            .copied()
            .unwrap_or_else(|| annotation_paint_extent(current, env));
        region = add_extent(region, extent);
    }
    // 3. Unchanged annotations whose place in the drawing order moved (bring to front, send back) repaint where they are
    let unchanged = |list: &'_ [Annotation], other: &HashMap<&str, &Annotation>| -> Vec<Annotation> {
        draw_order(list)
            .into_iter()
            .filter(|a| other.get(a.id.as_str()).is_some_and(|o| *o == *a))
            .cloned()
            .collect()
    };
    let old_order = unchanged(previous, &after);
    let new_order = unchanged(next, &before);
    // Both lists hold the same unchanged annotations; compare them position by position
    for (a, b) in old_order.iter().zip(new_order.iter()) {
        // Same annotation at the same depth: its stacking did not change
        if a.id == b.id {
            continue;
        }
        region = add_extent(region, annotation_paint_extent(a, env));
        region = add_extent(region, annotation_paint_extent(b, env));
    }
    region
}

/// `b` widened to whole pixels and clipped to a `width` x `height` picture; `None` when nothing of it is on the picture.
pub fn pixel_rect_of(b: &Bounds, width: u32, height: u32) -> Option<PixelRect> {
    // Float-to-int casts saturate, so even huge boxes clip correctly (NaN becomes 0)
    let left = (b.left.floor() as i64).max(0);
    let top = (b.top.floor() as i64).max(0);
    let right = (b.right.ceil() as i64).min(i64::from(width));
    let bottom = (b.bottom.ceil() as i64).min(i64::from(height));
    // Entirely off the picture (or empty)
    if right <= left || bottom <= top {
        return None;
    }
    Some(PixelRect {
        x: left,
        y: top,
        width: right - left,
        height: bottom - top,
    })
}

/// True when the extent touches the rectangle.
pub fn extent_touches(extent: &PaintExtent, rect: &PixelRect) -> bool {
    // The spotlight overlay touches everything; crop and cut-out nothing
    match extent {
        PaintExtent::All => true,
        PaintExtent::None => false,
        PaintExtent::Box(b) => {
            b.right > rect.x as f64
                && b.left < (rect.x + rect.width) as f64
                && b.bottom > rect.y as f64
                && b.top < (rect.y + rect.height) as f64
        }
    }
}
