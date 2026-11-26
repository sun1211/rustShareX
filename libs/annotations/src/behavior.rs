//! Behaviour of the annotation models: bounds, hit test, move, scale, clone and the step/balloon tails.
//!
//! Original: `GetBounds`, `HitTest`, `MoveBy`, `TransformPoints`, `Scale`, `Clone` of each `Annotation` class. Ported from:
//! `$TS .../annotations/behavior.ts`. Every function takes plain data and returns a new value; none modifies its input.

use crate::curved::{CURVE_SEGMENTS, curved_bounds, distance_to_path, offset_curve_point};
use crate::geometry::{
    bounds_contains, bounds_from_points, bounds_height, bounds_mid_x, bounds_mid_y, bounds_width, distance,
    distance_to_segment, inflate_bounds, union_bounds, unrotate_point,
};
use crate::step_type::format_step;
use crate::tail::{tail_bounds, tail_hit_test};
use crate::types::{Annotation, Bounds, Kind, Pt, TextExtent, TextMeasurer};

/// Smallest length that counts as a real direction.
const GEOMETRY_EPSILON: f64 = 0.001;
/// Padding of the step number text, in font sizes.
const TEXT_PADDING_MULTIPLIER: f64 = 0.35;
/// Distance of the default balloon tail below the body.
pub const DEFAULT_TAIL_OFFSET: f64 = 30.0;
/// Tail width relative to the average body size.
pub const TAIL_WIDTH_MULTIPLIER: f64 = 0.3;
/// Default hit-test tolerance (pixels).
pub const DEFAULT_HIT_TOLERANCE: f64 = 5.0;

/// Where geometry needs text metrics (the step number radius); `None` uses [`approximate_text_extent`].
pub type Env<'a> = Option<&'a dyn TextMeasurer>;

/// Stand-in metrics when the host supplies no measurer: the average glyph is 0.55 em (0.6 bold) wide.
pub fn approximate_text_extent(text: &str, size: f64, bold: bool) -> TextExtent {
    // Bold glyphs are wider on average
    let factor = if bold { 0.6 } else { 0.55 };
    TextExtent {
        width: text.chars().count() as f64 * size * factor,
        ascent: size * 0.93,
        descent: size * 0.27,
    }
}

/// Measures with the host's measurer, or approximately.
fn measure(env: Env<'_>, text: &str, size: f64, bold: bool) -> TextExtent {
    // The host's measurer wins
    match env {
        Some(m) => m.measure(text, size, bold),
        None => approximate_text_extent(text, size, bold),
    }
}

/// The step-number members: `(number, step_type, font_size, bold)`.
fn number_members(a: &Annotation) -> Option<(i32, crate::types::StepType, f64, bool)> {
    // Only step numbers have them
    if let Kind::Number {
        number,
        step_type,
        font_size,
        is_bold,
        ..
    } = &a.kind
    {
        Some((*number, *step_type, *font_size, *is_bold))
    } else {
        None
    }
}

/// The label drawn in a step number.
pub fn number_display_text(a: &Annotation) -> String {
    // Anything but a step has no label
    match number_members(a) {
        Some((n, step, _, _)) => format_step(n, step),
        None => String::new(),
    }
}

/// Original: `NumberAnnotation.CalculateRadius`: the larger of a font-based minimum and the measured text plus padding.
pub fn number_radius(a: &Annotation, env: Env<'_>) -> f64 {
    // Anything but a step has no radius
    let Some((_, _, font_size, bold)) = number_members(a) else {
        return 0.0;
    };
    // 1. Minimum radius from the font size
    let base_radius = (font_size * 0.7).max(12.0);
    let size = (font_size * 0.6).max(1.0);
    let m = measure(env, &number_display_text(a), size, bold);
    let text_height = m.descent + m.ascent;
    let padding = (font_size * TEXT_PADDING_MULTIPLIER).max(6.0);
    base_radius.max(m.width.max(text_height) * 0.5 + padding)
}

/// Original: `NumberAnnotation.TryGetTailPolygon`: the tail is the tangent triangle from the circle to the tail point.
pub fn number_tail_polygon(a: &Annotation, env: Env<'_>) -> Option<[Pt; 3]> {
    // Only placed, enabled step tails
    let Kind::Number {
        tail_point,
        tail_point_initialized,
        tail_enabled,
        ..
    } = &a.kind
    else {
        // Not a number annotation
        return None;
    };
    // No tail when switched off or never placed
    if !tail_enabled || !tail_point_initialized {
        return None;
    }
    let center = a.start_point;
    let radius = number_radius(a, env);
    // A degenerate circle has no tail
    if radius <= GEOMETRY_EPSILON {
        return None;
    }
    let tip = *tail_point;
    let dx = tip.x - center.x;
    let dy = tip.y - center.y;
    let length = dx.hypot(dy);
    // A tail point inside (or on) the circle draws nothing
    if length <= radius + GEOMETRY_EPSILON {
        return None;
    }
    let (nx, ny) = (dx / length, dy / length);
    let (perp_x, perp_y) = (-ny, nx);
    // The tangent points lie on the circle, `radius^2 / length` along the axis and `offset` to each side
    let projection = (radius * radius) / length;
    let offset = (radius * (length * length - radius * radius).sqrt()) / length;
    let (tcx, tcy) = (center.x + nx * projection, center.y + ny * projection);
    Some([
        Pt {
            x: tcx + perp_x * offset,
            y: tcy + perp_y * offset,
        },
        tip,
        Pt {
            x: tcx - perp_x * offset,
            y: tcy - perp_y * offset,
        },
    ])
}

/// The balloon tail members: `(tail_point, initialized, enabled)`.
fn balloon_tail(a: &Annotation) -> Option<(Pt, bool, bool)> {
    // Only speech balloons have them
    if let Kind::SpeechBalloon {
        tail_point,
        tail_point_initialized,
        tail_enabled,
        ..
    } = &a.kind
    {
        Some((*tail_point, *tail_point_initialized, *tail_enabled))
    } else {
        None
    }
}

/// The body box of a balloon.
fn balloon_bounds(a: &Annotation) -> Bounds {
    bounds_from_points(a.start_point, a.end_point)
}

/// Original: `HasTailPoint`: placed, or any non-origin value.
pub fn balloon_has_tail_point(a: &Annotation) -> bool {
    // Any non-origin or initialized tail counts
    match balloon_tail(a) {
        Some((p, init, _)) => init || p.x != 0.0 || p.y != 0.0,
        None => false,
    }
}

/// Original: `GetDefaultTailPoint`: 30 px below the bottom edge, centred.
pub fn balloon_default_tail_point(a: &Annotation) -> Pt {
    let b = balloon_bounds(a);
    Pt {
        x: bounds_mid_x(&b),
        y: b.bottom + DEFAULT_TAIL_OFFSET,
    }
}

/// The stored tail point, or the default one when none was placed.
pub fn balloon_effective_tail_point(a: &Annotation) -> Pt {
    // A placed tail wins over the default
    match balloon_tail(a) {
        Some((p, _, _)) if balloon_has_tail_point(a) => p,
        _ => balloon_default_tail_point(a),
    }
}

/// Original: `TryGetSegmentExitPoint`: where the segment start to end leaves the box.
fn segment_exit_point(b: &Bounds, start: Pt, end: Pt) -> Option<Pt> {
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let mut best_t = f64::INFINITY;
    let mut best: Option<Pt> = None;
    // Considers the intersection at parameter t when it lies on the segment, inside the box and earlier than the best so far
    let mut consider = |t: f64| {
        // Outside the segment or not earlier than the best
        if t < -GEOMETRY_EPSILON || t > 1.0 + GEOMETRY_EPSILON || t >= best_t {
            return;
        }
        let x = start.x + dx * t;
        let y = start.y + dy * t;
        // Off the box
        if x < b.left - GEOMETRY_EPSILON
            || x > b.right + GEOMETRY_EPSILON
            || y < b.top - GEOMETRY_EPSILON
            || y > b.bottom + GEOMETRY_EPSILON
        {
            // The hit lies outside the box: not a valid exit
            return;
        }
        best_t = t.clamp(0.0, 1.0);
        best = Some(Pt {
            x: x.clamp(b.left, b.right),
            y: y.clamp(b.top, b.bottom),
        });
    };
    // Vertical box edges
    if dx.abs() > GEOMETRY_EPSILON {
        consider((b.left - start.x) / dx);
        consider((b.right - start.x) / dx);
    }
    // Horizontal box edges
    if dy.abs() > GEOMETRY_EPSILON {
        consider((b.top - start.y) / dy);
        consider((b.bottom - start.y) / dy);
    }
    best
}

/// Original: `SpeechBalloonAnnotation.TryGetTailPolygon`.
pub fn balloon_tail_polygon(a: &Annotation) -> Option<[Pt; 3]> {
    // Switched off (or not a balloon)
    let (_, _, enabled) = balloon_tail(a)?;
    // A disabled tail draws nothing
    if !enabled {
        // No polygon
        return None;
    }
    let b = balloon_bounds(a);
    // An empty body has no tail
    if bounds_width(&b) <= 0.0 || bounds_height(&b) <= 0.0 {
        return None;
    }
    let tip = balloon_effective_tail_point(a);
    // A tail point inside the body is hidden
    if bounds_contains(&b, tip) {
        return None;
    }
    let center = Pt {
        x: bounds_mid_x(&b),
        y: bounds_mid_y(&b),
    };
    let dx = tip.x - center.x;
    let dy = tip.y - center.y;
    let length = dx.hypot(dy);
    // Tip on the centre: no direction
    if length <= GEOMETRY_EPSILON {
        return None;
    }
    let (nx, ny) = (dx / length, dy / length);
    let average = (bounds_width(&b) + bounds_height(&b)) / 2.0;
    let tail_width = (TAIL_WIDTH_MULTIPLIER * average).min(bounds_width(&b).min(bounds_height(&b)));
    // A too-thin tail is hidden
    if tail_width <= GEOMETRY_EPSILON {
        return None;
    }
    let half = tail_width / 2.0;
    let (perp_x, perp_y) = (-ny, nx);
    let base_start = Pt {
        x: center.x + perp_x * half,
        y: center.y + perp_y * half,
    };
    let base_end = Pt {
        x: center.x - perp_x * half,
        y: center.y - perp_y * half,
    };
    // Both base corners must leave the body
    let exit_start = segment_exit_point(&b, base_start, tip)?;
    let exit_end = segment_exit_point(&b, base_end, tip)?;
    Some([exit_start, tip, exit_end])
}

/// Original: `IsTailVisible` of the speech balloon.
pub fn balloon_tail_visible(a: &Annotation) -> bool {
    // Enabled and outside the body
    match balloon_tail(a) {
        Some((_, _, enabled)) => {
            enabled && !bounds_contains(&balloon_bounds(a), balloon_effective_tail_point(a))
        }
        None => false,
    }
}

/// Original: `GetBounds`.
pub fn get_bounds(a: &Annotation, env: Env<'_>) -> Bounds {
    // Per type: curves, point lists, circles and minimum-size text override the plain start/end box
    match &a.kind {
        Kind::Line { .. } | Kind::Arrow { .. } => curved_bounds(a),
        Kind::Freehand { points, .. } => {
            // No points: an empty box
            let Some(first) = points.first() else {
                return Bounds::default();
            };
            let mut b = Bounds {
                left: first.x,
                top: first.y,
                right: first.x,
                bottom: first.y,
            };
            // Grow the box over every point
            for p in points {
                b.left = b.left.min(p.x);
                b.top = b.top.min(p.y);
                b.right = b.right.max(p.x);
                b.bottom = b.bottom.max(p.y);
            }
            b
        }
        Kind::Text { .. } => {
            let b = bounds_from_points(a.start_point, a.end_point);
            // Text boxes are at least 10 x 10 so they stay selectable
            Bounds {
                left: b.left,
                top: b.top,
                // Widen a too-narrow box to the minimum
                right: if bounds_width(&b) < 10.0 {
                    b.left + 10.0
                } else {
                    b.right
                },
                // Heighten a too-short box to the minimum
                bottom: if bounds_height(&b) < 10.0 {
                    b.top + 10.0
                } else {
                    b.bottom
                },
            }
        }
        Kind::Number { .. } => {
            let r = number_radius(a, env);
            Bounds {
                left: a.start_point.x - r,
                top: a.start_point.y - r,
                right: a.start_point.x + r,
                bottom: a.start_point.y + r,
            }
        }
        Kind::Rectangle { .. }
        | Kind::Ellipse { .. }
        | Kind::Crop {}
        | Kind::CutOut { .. }
        | Kind::Image { .. }
        | Kind::Cursor { .. }
        | Kind::Emoji { .. }
        | Kind::SmartEraser { .. }
        | Kind::SpeechBalloon { .. }
        | Kind::Blur(_)
        | Kind::Pixelate(_)
        | Kind::Highlight(_)
        | Kind::Magnify(_)
        | Kind::Spotlight { .. } => bounds_from_points(a.start_point, a.end_point),
    }
}

/// The tail triangle of a step number or speech balloon, when it has one.
pub fn tail_polygon(a: &Annotation, env: Env<'_>) -> Option<[Pt; 3]> {
    // Only these two types have tails
    match &a.kind {
        Kind::Number { .. } => number_tail_polygon(a, env),
        Kind::SpeechBalloon { .. } => balloon_tail_polygon(a),
        Kind::Rectangle { .. }
        | Kind::Ellipse { .. }
        | Kind::Line { .. }
        | Kind::Arrow { .. }
        | Kind::Freehand { .. }
        | Kind::Crop {}
        | Kind::CutOut { .. }
        | Kind::Image { .. }
        | Kind::Cursor { .. }
        | Kind::Emoji { .. }
        | Kind::SmartEraser { .. }
        | Kind::Text { .. }
        | Kind::Blur(_)
        | Kind::Pixelate(_)
        | Kind::Highlight(_)
        | Kind::Magnify(_)
        | Kind::Spotlight { .. } => None,
    }
}

/// Original: `GetInteractionBounds` of the step number and speech balloon: the body plus its tail.
pub fn get_interaction_bounds(a: &Annotation, tolerance: f64, env: Env<'_>) -> Bounds {
    let mut b = get_bounds(a, env);
    // The tail extends the box
    if let Some([s, tip, e]) = tail_polygon(a, env) {
        b = union_bounds(&b, &tail_bounds(s, tip, e));
    }
    // A positive tolerance inflates the box
    if tolerance > 0.0 {
        inflate_bounds(&b, tolerance, tolerance)
    } else {
        b
    }
}

/// The unrotated point is inside the inflated bounds.
fn inflated_contains(a: &Annotation, point: Pt, tolerance: f64, env: Env<'_>) -> bool {
    let b = get_bounds(a, env);
    bounds_contains(
        &inflate_bounds(&b, tolerance, tolerance),
        unrotate_point(point, &b, a.rotation_angle),
    )
}

/// Inside the (inflated) bounds, or inside the inflated ellipse when `ellipse` is set.
fn box_or_ellipse_contains(b: &Bounds, point: Pt, tolerance: f64, ellipse: bool) -> bool {
    let inflated = inflate_bounds(b, tolerance, tolerance);
    // Rectangles: a plain containment test
    if !ellipse {
        return bounds_contains(&inflated, point);
    }
    let rx = bounds_width(&inflated) / 2.0;
    let ry = bounds_height(&inflated) / 2.0;
    // A flat ellipse contains nothing
    if rx <= 0.0 || ry <= 0.0 {
        return false;
    }
    let nx = (point.x - bounds_mid_x(&inflated)) / rx;
    let ny = (point.y - bounds_mid_y(&inflated)) / ry;
    nx * nx + ny * ny <= 1.0
}

/// Original: `HitTest`: `tolerance` defaults to 5 for every type ([`DEFAULT_HIT_TOLERANCE`]).
pub fn hit_test(a: &Annotation, point: Pt, tolerance: f64, env: Env<'_>) -> bool {
    // Each type tests against its own shape
    match &a.kind {
        Kind::Rectangle { .. }
        | Kind::Image { .. }
        | Kind::Cursor { .. }
        | Kind::Emoji { .. }
        | Kind::SmartEraser { .. }
        | Kind::Text { .. } => inflated_contains(a, point, tolerance, env),
        Kind::Ellipse { .. } => {
            let b = get_bounds(a, env);
            let p = unrotate_point(point, &b, a.rotation_angle);
            // Quick reject by the inflated box
            if !bounds_contains(&inflate_bounds(&b, tolerance, tolerance), p) {
                return false;
            }
            let rx = bounds_width(&b) / 2.0 + tolerance;
            let ry = bounds_height(&b) / 2.0 + tolerance;
            // Degenerate radii
            if rx <= 0.0 || ry <= 0.0 {
                return false;
            }
            let dx = p.x - bounds_mid_x(&b);
            let dy = p.y - bounds_mid_y(&b);
            (dx * dx) / (rx * rx) + (dy * dy) / (ry * ry) <= 1.0
        }
        Kind::Line { .. } | Kind::Arrow { .. } => distance_to_path(a, point, CURVE_SEGMENTS) <= tolerance,
        Kind::Freehand { points, .. } => {
            // Cheap box test first, then every segment
            if !bounds_contains(&inflate_bounds(&get_bounds(a, env), tolerance, tolerance), point) {
                return false;
            }
            // One close segment is enough
            points
                .windows(2)
                .any(|w| matches!(w, [p, q] if distance_to_segment(point, *p, *q) <= tolerance))
        }
        Kind::Crop {} => {
            let b = get_bounds(a, env);
            // On the border: inside the outer box but outside the inner one
            bounds_contains(&inflate_bounds(&b, tolerance, tolerance), point)
                && !bounds_contains(&inflate_bounds(&b, -tolerance, -tolerance), point)
        }
        Kind::CutOut { is_vertical } => {
            let b = get_bounds(a, env);
            // The strip's centre line
            if *is_vertical {
                (point.x - bounds_mid_x(&b)).abs() <= tolerance
            } else {
                (point.y - bounds_mid_y(&b)).abs() <= tolerance
            }
        }
        Kind::Number { .. } => {
            // The circle, or its tail
            if distance(point, a.start_point) <= number_radius(a, env) + tolerance {
                return true;
            }
            matches!(number_tail_polygon(a, env), Some([s, t, e]) if tail_hit_test(point, s, t, e, tolerance))
        }
        Kind::SpeechBalloon { .. } => {
            let b = get_bounds(a, env);
            let p = unrotate_point(point, &b, a.rotation_angle);
            // The body, or the tail
            if bounds_contains(&inflate_bounds(&b, tolerance, tolerance), p) {
                return true;
            }
            matches!(balloon_tail_polygon(a), Some([s, t, e]) if tail_hit_test(p, s, t, e, tolerance))
        }
        Kind::Blur(e) | Kind::Pixelate(e) | Kind::Highlight(e) | Kind::Magnify(e) => {
            let b = get_bounds(a, env);
            box_or_ellipse_contains(
                &b,
                unrotate_point(point, &b, a.rotation_angle),
                tolerance,
                e.is_ellipse,
            )
        }
        Kind::Spotlight { is_ellipse, .. } => {
            box_or_ellipse_contains(&get_bounds(a, env), point, tolerance, *is_ellipse)
        }
    }
}

/// Original: `TransformAdditionalPoints`: the points besides start and end (freehand path, tails).
pub fn transform_additional_points(a: &Annotation, transform: &dyn Fn(Pt) -> Pt) -> Annotation {
    let mut out = a.clone();
    // Only freehand paths and tails carry extra points
    match &mut out.kind {
        Kind::Freehand { points, .. } => {
            // Every path point moves
            for p in points.iter_mut() {
                *p = transform(*p);
            }
        }
        Kind::Number {
            tail_point,
            tail_point_initialized,
            ..
        } => {
            // An unplaced tail stays unplaced
            if *tail_point_initialized {
                *tail_point = transform(*tail_point);
            }
        }
        Kind::SpeechBalloon { .. } => {
            let tip = transform(balloon_effective_tail_point(a));
            // The implicit tail becomes a placed one
            if let Kind::SpeechBalloon {
                tail_point,
                tail_point_initialized,
                ..
            } = &mut out.kind
            {
                *tail_point = tip;
                *tail_point_initialized = true;
            }
        }
        Kind::Rectangle { .. }
        | Kind::Ellipse { .. }
        | Kind::Line { .. }
        | Kind::Arrow { .. }
        | Kind::Crop {}
        | Kind::CutOut { .. }
        | Kind::Image { .. }
        | Kind::Cursor { .. }
        | Kind::Emoji { .. }
        | Kind::SmartEraser { .. }
        | Kind::Text { .. }
        | Kind::Blur(_)
        | Kind::Pixelate(_)
        | Kind::Highlight(_)
        | Kind::Magnify(_)
        | Kind::Spotlight { .. } => {}
    }
    out
}

/// Original: `TransformPoints`: start, end and the additional points through `transform`.
pub fn transform_points(a: &Annotation, transform: &dyn Fn(Pt) -> Pt) -> Annotation {
    let mut moved = a.clone();
    moved.start_point = transform(a.start_point);
    moved.end_point = transform(a.end_point);
    transform_additional_points(&moved, transform)
}

/// Original: `MoveBy`: selection drag or keyboard nudge.
pub fn move_by(a: &Annotation, dx: f64, dy: f64) -> Annotation {
    let shift = move |p: Pt| Pt {
        x: p.x + dx,
        y: p.y + dy,
    };
    let mut moved = a.clone();
    moved.start_point = shift(a.start_point);
    moved.end_point = shift(a.end_point);
    // Types whose geometry is not just start/end
    match &a.kind {
        // A freehand selection is positioned by its path points, not its drawing endpoints
        Kind::Freehand { .. } => transform_additional_points(a, &shift),
        Kind::Line { .. } | Kind::Arrow { .. } => offset_curve_point(&moved, dx, dy),
        Kind::Number { .. } => transform_additional_points(&moved, &shift),
        Kind::SpeechBalloon { .. } => {
            // The implicit tail is resolved before the body moves, since its default position depends on the body
            let tip = shift(balloon_effective_tail_point(a));
            // Write the placed tail
            if let Kind::SpeechBalloon {
                tail_point,
                tail_point_initialized,
                ..
            } = &mut moved.kind
            {
                *tail_point = tip;
                *tail_point_initialized = true;
            }
            moved
        }
        Kind::Rectangle { .. }
        | Kind::Ellipse { .. }
        | Kind::Crop {}
        | Kind::CutOut { .. }
        | Kind::Image { .. }
        | Kind::Cursor { .. }
        | Kind::Emoji { .. }
        | Kind::SmartEraser { .. }
        | Kind::Text { .. }
        | Kind::Blur(_)
        | Kind::Pixelate(_)
        | Kind::Highlight(_)
        | Kind::Magnify(_)
        | Kind::Spotlight { .. } => moved,
    }
}

/// Original: `Scale`: points scale, the stroke by the smaller factor, text by the vertical factor.
pub fn scale_annotation(a: &Annotation, scale_x: f64, scale_y: f64) -> Annotation {
    let mut out = transform_points(a, &move |p| Pt {
        x: p.x * scale_x,
        y: p.y * scale_y,
    });
    out.stroke_width *= scale_x.min(scale_y);
    // Text font size follows the vertical factor
    if let Kind::Text { font_size, .. } = &mut out.kind {
        *font_size *= scale_y;
    }
    out
}

/// Original: `ResizeTail`: keeps the tail at the same relative position when the body is resized.
pub fn resize_balloon_tail(a: &Annotation, previous: &Bounds, next: &Bounds) -> Annotation {
    // Nothing to keep without a tail or a previous size
    if !balloon_has_tail_point(a) || bounds_width(previous) <= 0.0 || bounds_height(previous) <= 0.0 {
        return a.clone();
    }
    let tail = balloon_effective_tail_point(a);
    let sx = bounds_width(next) / bounds_width(previous);
    let sy = bounds_height(next) / bounds_height(previous);
    let mut out = a.clone();
    // Write the rescaled tail
    if let Kind::SpeechBalloon {
        tail_point,
        tail_point_initialized,
        ..
    } = &mut out.kind
    {
        *tail_point = Pt {
            x: next.left + (tail.x - previous.left) * sx,
            y: next.top + (tail.y - previous.top) * sy,
        };
        *tail_point_initialized = true;
    }
    out
}

/// Original: `Clone`: a deep copy for history (owned vectors and pixels are copied, the id is kept).
pub fn clone_annotation(a: &Annotation) -> Annotation {
    a.clone()
}
