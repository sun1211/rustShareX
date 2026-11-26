//! Cut-out adjustment of other annotations.
//!
//! Original: `CutOutAnnotation.AdjustAnnotation`. Ported from: `$TS .../annotations/cut-out.ts`. After a strip of the image is
//! removed, annotations inside it are dropped, those after it shift back, those crossing it are collapsed onto the cut edge.

use crate::behavior::{get_bounds, transform_additional_points};
use crate::types::{Annotation, Pt};

/// Returns the annotation moved for the cut `[start_pos, end_pos)` (vertical cut = columns), or `None` when it lay completely
/// inside the removed strip and must be deleted. An annotation entirely before the cut is returned unchanged.
pub fn adjust_annotation_for_cut_out(
    a: &Annotation,
    start_pos: f64,
    end_pos: f64,
    is_vertical: bool,
) -> Option<Annotation> {
    let b = get_bounds(a, None);
    // The extent along the cut axis
    let (leading, trailing) = if is_vertical {
        (b.left, b.right)
    } else {
        (b.top, b.bottom)
    };
    // Completely inside the removed strip
    if leading >= start_pos && trailing <= end_pos {
        return None;
    }
    let is_after_cut = leading >= end_pos;
    // Before the cut and not reaching into it: nothing changes
    if !is_after_cut && trailing <= end_pos {
        return Some(a.clone());
    }
    let cut_length = end_pos - start_pos;
    // Writes a position back into the cut axis
    let with_position = move |p: Pt, position: f64| {
        // The vertical strip moves x, the horizontal one y
        if is_vertical {
            Pt { x: position, y: p.y }
        } else {
            Pt { x: p.x, y: position }
        }
    };
    // End points: inside the strip they snap to its start (unless the annotation is after it), then everything shifts back
    let shift_endpoint = move |p: Pt| {
        // The coordinate along the cut axis
        let mut position = if is_vertical { p.x } else { p.y };
        // A point inside the strip snaps to its start
        if !is_after_cut && position > start_pos && position < end_pos {
            position = start_pos;
        }
        with_position(p, position - cut_length)
    };
    // Additional points (freehand path, tails): shift when past the strip, snap when inside it
    let collapse_point = move |p: Pt| {
        // The coordinate along the cut axis
        let mut position = if is_vertical { p.x } else { p.y };
        // Past the strip: shift back
        if position >= end_pos {
            position -= cut_length;
        // Inside the strip: snap to its start
        } else if position > start_pos {
            position = start_pos;
        }
        with_position(p, position)
    };
    let mut shifted = a.clone();
    shifted.start_point = shift_endpoint(a.start_point);
    shifted.end_point = shift_endpoint(a.end_point);
    Some(transform_additional_points(&shifted, &collapse_point))
}
