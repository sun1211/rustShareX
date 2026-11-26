//! Small geometry helpers shared by the annotation models.
//!
//! Original: `SKPoint`/`SKRect` usage, `Annotation.GetUnrotatedPoint`, the `DistanceToSegment` copies in the annotation
//! classes. Ported from: `$TS .../annotations/geometry.ts`.

use crate::types::{Bounds, Pt};

/// Original: `new SKRect(min(a.x, b.x), min(a.y, b.y), max(a.x, b.x), max(a.y, b.y))`.
pub fn bounds_from_points(a: Pt, b: Pt) -> Bounds {
    Bounds {
        left: a.x.min(b.x),
        top: a.y.min(b.y),
        right: a.x.max(b.x),
        bottom: a.y.max(b.y),
    }
}

/// Width of a box.
pub fn bounds_width(b: &Bounds) -> f64 {
    b.right - b.left
}

/// Height of a box.
pub fn bounds_height(b: &Bounds) -> f64 {
    b.bottom - b.top
}

/// Horizontal centre of a box.
pub fn bounds_mid_x(b: &Bounds) -> f64 {
    (b.left + b.right) / 2.0
}

/// Vertical centre of a box.
pub fn bounds_mid_y(b: &Bounds) -> f64 {
    (b.top + b.bottom) / 2.0
}

/// Original: `SKRect.Inflate`.
pub fn inflate_bounds(b: &Bounds, dx: f64, dy: f64) -> Bounds {
    Bounds {
        left: b.left - dx,
        top: b.top - dy,
        right: b.right + dx,
        bottom: b.bottom + dy,
    }
}

/// Original: `SKRect.Union`.
pub fn union_bounds(a: &Bounds, b: &Bounds) -> Bounds {
    Bounds {
        left: a.left.min(b.left),
        top: a.top.min(b.top),
        right: a.right.max(b.right),
        bottom: a.bottom.max(b.bottom),
    }
}

/// Original: `SKRect.Contains(point)`: left/top inclusive, right/bottom exclusive.
pub fn bounds_contains(b: &Bounds, p: Pt) -> bool {
    p.x >= b.left && p.x < b.right && p.y >= b.top && p.y < b.bottom
}

/// Euclidean distance.
pub fn distance(a: Pt, b: Pt) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// Distance from `p` to the segment `v`-`w`; a zero-length segment is the distance to `v`.
pub fn distance_to_segment(p: Pt, v: Pt, w: Pt) -> f64 {
    let l2 = (v.x - w.x) * (v.x - w.x) + (v.y - w.y) * (v.y - w.y);
    // A zero-length segment is a point
    if l2 == 0.0 {
        return distance(p, v);
    }
    // Projection parameter clamped to the segment
    let t = (((p.x - v.x) * (w.x - v.x) + (p.y - v.y) * (w.y - v.y)) / l2).clamp(0.0, 1.0);
    distance(
        p,
        Pt {
            x: v.x + t * (w.x - v.x),
            y: v.y + t * (w.y - v.y),
        },
    )
}

/// Original: `GetUnrotatedPoint`: rotates `point` by `-angle` around the box centre.
pub fn unrotate_point(point: Pt, b: &Bounds, rotation_angle: f64) -> Pt {
    // No rotation: the point as it is
    if rotation_angle == 0.0 {
        return point;
    }
    rotate_around(
        point,
        Pt {
            x: bounds_mid_x(b),
            y: bounds_mid_y(b),
        },
        -rotation_angle,
    )
}

/// Rotates `point` by `+angle` degrees around `center` (original: `AnnotationCoordinateHelper.RotatePoint`).
pub fn rotate_point(point: Pt, center: Pt, angle_degrees: f64) -> Pt {
    // No rotation: the point as it is
    if angle_degrees == 0.0 {
        return point;
    }
    rotate_around(point, center, angle_degrees)
}

/// The rotation arithmetic shared by both directions.
fn rotate_around(point: Pt, center: Pt, angle_degrees: f64) -> Pt {
    // Standard 2-D rotation about the centre: translate, rotate, translate back
    let rad = angle_degrees.to_radians();
    let (sin, cos) = rad.sin_cos();
    let dx = point.x - center.x;
    let dy = point.y - center.y;
    Pt {
        x: center.x + dx * cos - dy * sin,
        y: center.y + dx * sin + dy * cos,
    }
}
