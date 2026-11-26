//! The optional quadratic curve of lines and arrows.
//!
//! Original: `CurvedSegmentHelper`. Ported from: `$TS .../annotations/curved-segment.ts`. The curve point is the point the
//! curve passes through; the Bezier control point is derived from it. The Modern arrow style does not support curves.
//! Every function accepts any annotation: types without a curve are straight and unchanged.

use crate::geometry::{distance, distance_to_segment};
use crate::types::{Annotation, ArrowStyle, Bounds, Kind, Pt};

/// A curve point closer than this to the midpoint counts as straight.
const CURVE_TOLERANCE_EPSILON: f64 = 0.5;

/// Original: `SupportsCurve`: lines and every arrow except the Modern one.
pub fn supports_curve(a: &Annotation) -> bool {
    match &a.kind {
        // The Modern arrow is a closed outline and never bends
        Kind::Arrow { style, .. } => *style != ArrowStyle::Modern,
        Kind::Line { .. } => true,
        Kind::Rectangle { .. }
        | Kind::Ellipse { .. }
        | Kind::Freehand { .. }
        | Kind::Crop {}
        | Kind::CutOut { .. }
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
        | Kind::Magnify(_)
        | Kind::Spotlight { .. } => false,
    }
}

/// The stored curve point and its activation flag, for lines and arrows.
fn curve_state(a: &Annotation) -> Option<(Pt, bool)> {
    // Only lines and arrows carry the members
    if let Kind::Line {
        curve_point,
        curve_point_activated,
        ..
    }
    | Kind::Arrow {
        curve_point,
        curve_point_activated,
        ..
    } = &a.kind
    {
        Some((*curve_point, *curve_point_activated))
    } else {
        None
    }
}

/// Writes the curve members of a line or arrow; other types are left alone.
fn with_curve(a: &Annotation, point: Pt, activated: bool) -> Annotation {
    let mut out = a.clone();
    // Only lines and arrows carry the members
    if let Kind::Line {
        curve_point,
        curve_point_activated,
        ..
    }
    | Kind::Arrow {
        curve_point,
        curve_point_activated,
        ..
    } = &mut out.kind
    {
        *curve_point = point;
        *curve_point_activated = activated;
    }
    out
}

/// Centre of a segment.
pub fn midpoint(start: Pt, end: Pt) -> Pt {
    Pt {
        x: (start.x + end.x) * 0.5,
        y: (start.y + end.y) * 0.5,
    }
}

/// Original: `GetEffectiveCurvePoint`.
pub fn effective_curve_point(a: &Annotation) -> Pt {
    // An activated, supported curve point wins; otherwise the midpoint
    match curve_state(a) {
        Some((point, true)) if supports_curve(a) => point,
        _ => midpoint(a.start_point, a.end_point),
    }
}

/// Control point of the quadratic Bezier that passes through `anchor` at t = 0.5.
pub fn quadratic_control_point_for(start: Pt, end: Pt, anchor: Pt) -> Pt {
    Pt {
        x: 2.0 * anchor.x - 0.5 * (start.x + end.x),
        y: 2.0 * anchor.y - 0.5 * (start.y + end.y),
    }
}

/// Bezier control point of a line or arrow.
pub fn quadratic_control_point(a: &Annotation) -> Pt {
    quadratic_control_point_for(a.start_point, a.end_point, effective_curve_point(a))
}

/// Original: `HasCurve`: activated, supported, and more than half a pixel away from the midpoint.
pub fn has_curve(a: &Annotation) -> bool {
    // The Modern arrow and a curve never dragged are straight
    let Some((point, true)) = curve_state(a) else {
        return false;
    };
    // Unsupported styles are straight
    if !supports_curve(a) {
        return false;
    }
    let mid = midpoint(a.start_point, a.end_point);
    let dx = point.x - mid.x;
    let dy = point.y - mid.y;
    dx * dx + dy * dy > CURVE_TOLERANCE_EPSILON * CURVE_TOLERANCE_EPSILON
}

/// Original: `ResetCurvePoint`.
pub fn reset_curve_point(a: &Annotation) -> Annotation {
    with_curve(a, midpoint(a.start_point, a.end_point), false)
}

/// Original: `EnsureCurveActivated`.
pub fn ensure_curve_activated(a: &Annotation) -> Annotation {
    // Unsupported styles stay straight
    if !supports_curve(a) {
        return reset_curve_point(a);
    }
    // Already activated: nothing to do
    if matches!(curve_state(a), Some((_, true))) {
        return a.clone();
    }
    with_curve(a, midpoint(a.start_point, a.end_point), true)
}

/// Original: `SetCurvePoint`.
pub fn set_curve_point(a: &Annotation, curve_point: Pt) -> Annotation {
    // Unsupported styles stay straight
    if !supports_curve(a) {
        return reset_curve_point(a);
    }
    with_curve(a, curve_point, true)
}

/// Original: `OffsetCurvePoint`: moves an activated curve point with the shape.
pub fn offset_curve_point(a: &Annotation, dx: f64, dy: f64) -> Annotation {
    // Only an activated, supported curve point moves
    match curve_state(a) {
        Some((point, true)) if supports_curve(a) => with_curve(
            a,
            Pt {
                x: point.x + dx,
                y: point.y + dy,
            },
            true,
        ),
        _ => a.clone(),
    }
}

/// Original: `SetEndpoints`: a curve that was activated but neutral stays neutral at the new midpoint.
pub fn set_endpoints(a: &Annotation, start: Pt, end: Pt) -> Annotation {
    let keep_neutral = supports_curve(a) && matches!(curve_state(a), Some((_, true))) && !has_curve(a);
    let mut moved = a.clone();
    moved.start_point = start;
    moved.end_point = end;
    // A neutral activated curve point follows the new midpoint
    if keep_neutral {
        return with_curve(&moved, midpoint(start, end), true);
    }
    // Unsupported styles reset the curve
    if !supports_curve(&moved) {
        return reset_curve_point(&moved);
    }
    moved
}

/// Original: `SampleQuadraticBezier`.
fn sample_quadratic_bezier(start: Pt, control: Pt, end: Pt, segments: usize) -> Vec<Pt> {
    let count = segments.max(2);
    let mut points = Vec::with_capacity(count + 1);
    // t = 0 ... 1 in equal steps
    for i in 0..=count {
        let t = i as f64 / count as f64;
        let u = 1.0 - t;
        points.push(Pt {
            x: u * u * start.x + 2.0 * u * t * control.x + t * t * end.x,
            y: u * u * start.y + 2.0 * u * t * control.y + t * t * end.y,
        });
    }
    points
}

/// Original: `GetPathPoints`: two points when straight, else the curve sampled in `segments` steps.
pub fn path_points(a: &Annotation, segments: usize) -> Vec<Pt> {
    // A bent curve is sampled, a straight one is its two ends
    if has_curve(a) {
        sample_quadratic_bezier(a.start_point, quadratic_control_point(a), a.end_point, segments)
    } else {
        vec![a.start_point, a.end_point]
    }
}

/// Segments used to sample a curve (original default).
pub const CURVE_SEGMENTS: usize = 24;

/// Original: `DistanceToPath`.
pub fn distance_to_path(a: &Annotation, point: Pt, segments: usize) -> f64 {
    let points = path_points(a, segments);
    let mut min = f64::MAX;
    // The closest of the consecutive segments
    for pair in points.windows(2) {
        // `windows(2)` always yields two points
        if let [v, w] = pair {
            min = min.min(distance_to_segment(point, *v, *w));
        }
    }
    // A single point is measured directly (cannot happen with two points, kept like the original)
    match points.as_slice() {
        [only] => distance(point, *only),
        _ => min,
    }
}

/// Original: `GetBounds` of the sampled path.
pub fn curved_bounds(a: &Annotation) -> Bounds {
    let points = path_points(a, CURVE_SEGMENTS);
    let mut b = Bounds {
        left: a.start_point.x,
        top: a.start_point.y,
        right: a.start_point.x,
        bottom: a.start_point.y,
    };
    // Grow the box over every sample
    for p in &points {
        b.left = b.left.min(p.x);
        b.top = b.top.min(p.y);
        b.right = b.right.max(p.x);
        b.bottom = b.bottom.max(p.y);
    }
    b
}

/// The tangent, or the chord when the tangent vanishes.
fn tangent_or_chord(a: &Annotation, tangent: Pt) -> Pt {
    // A degenerate tangent falls back to the chord
    if tangent.x.abs() < 0.001 && tangent.y.abs() < 0.001 {
        Pt {
            x: a.end_point.x - a.start_point.x,
            y: a.end_point.y - a.start_point.y,
        }
    } else {
        tangent
    }
}

/// Original: `GetQuadraticTangentAtStart`: falls back to the chord when degenerate.
pub fn tangent_at_start(a: &Annotation) -> Pt {
    let control = quadratic_control_point(a);
    tangent_or_chord(
        a,
        Pt {
            x: control.x - a.start_point.x,
            y: control.y - a.start_point.y,
        },
    )
}

/// Original: `GetQuadraticTangentAtEnd`.
pub fn tangent_at_end(a: &Annotation) -> Pt {
    let control = quadratic_control_point(a);
    tangent_or_chord(
        a,
        Pt {
            x: a.end_point.x - control.x,
            y: a.end_point.y - control.y,
        },
    )
}
