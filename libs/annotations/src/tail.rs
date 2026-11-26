//! Bounds and hit test of the triangular tail of speech balloons and step numbers.
//!
//! Original: `TailGeometryHelper`. Ported from: `$TS .../annotations/tail-geometry.ts`.

use crate::geometry::distance_to_segment;
use crate::types::{Bounds, Pt};

/// Box around the three tail points.
pub fn tail_bounds(base_start: Pt, tip: Pt, base_end: Pt) -> Bounds {
    Bounds {
        left: base_start.x.min(tip.x).min(base_end.x),
        top: base_start.y.min(tip.y).min(base_end.y),
        right: base_start.x.max(tip.x).max(base_end.x),
        bottom: base_start.y.max(tip.y).max(base_end.y),
    }
}

/// Signed area helper of the point-in-triangle test.
fn sign(p1: Pt, p2: Pt, p3: Pt) -> f64 {
    (p1.x - p3.x) * (p2.y - p3.y) - (p2.x - p3.x) * (p1.y - p3.y)
}

/// Inside (or on an edge of) the triangle.
fn point_in_triangle(point: Pt, a: Pt, b: Pt, c: Pt) -> bool {
    let d1 = sign(point, a, b);
    let d2 = sign(point, b, c);
    let d3 = sign(point, c, a);
    // Inside when the three signs do not disagree
    !((d1 < 0.0 || d2 < 0.0 || d3 < 0.0) && (d1 > 0.0 || d2 > 0.0 || d3 > 0.0))
}

/// Inside the triangle or within `tolerance` of one of its edges.
pub fn tail_hit_test(point: Pt, base_start: Pt, tip: Pt, base_end: Pt, tolerance: f64) -> bool {
    point_in_triangle(point, base_start, tip, base_end)
        || distance_to_segment(point, base_start, tip) <= tolerance
        || distance_to_segment(point, tip, base_end) <= tolerance
        || distance_to_segment(point, base_end, base_start) <= tolerance
}
