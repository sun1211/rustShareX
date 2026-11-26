//! Arrow head and shaft geometry.
//!
//! Original: `ArrowAnnotation.Compute*` statics and the `Create*ArrowGeometry` visuals. Ported from:
//! `$TS .../annotations/arrow-geometry.ts`. The geometry is a list of path figures; the renderer turns them into a path.

use crate::curved::{has_curve, quadratic_control_point, tangent_at_end, tangent_at_start};
use crate::types::{Annotation, ArrowStyle, Kind, Pt};

/// Head length in half widths.
const ARROW_HEAD_LENGTH_RATIO: f64 = 3.0;
/// Depth of the swept-back curve in half widths.
const ARROW_HEAD_BACK_CURVE_DEPTH_RATIO: f64 = 0.5;
/// Distance of the back-curve control point in half widths.
const ARROW_HEAD_BACK_CURVE_CONTROL_RATIO: f64 = 2.0;
/// Head half width of a freehand arrow, in stroke widths (the Classic multiplier).
const FREEHAND_HEAD_HALF_WIDTH_RATIO: f64 = 2.0;

/// Original: head width multipliers per style (applied to the stroke width).
pub fn arrow_head_width_multiplier(style: ArrowStyle) -> f64 {
    match style {
        ArrowStyle::Line | ArrowStyle::Basic => 1.75,
        ArrowStyle::Modern => 3.0,
        ArrowStyle::Classic | ArrowStyle::Double => 2.0,
    }
}

/// Points of a Classic or Double head.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArrowCapPoints {
    /// Left base corner.
    pub left_base: Pt,
    /// Right base corner.
    pub right_base: Pt,
    /// Control point of the swept-back edge.
    pub back_curve_control: Pt,
    /// Depth of the swept-back edge.
    pub back_curve_depth: f64,
}

/// Base corners of a triangle head.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TwoBasePoints {
    /// Left base corner.
    pub left_base: Pt,
    /// Right base corner.
    pub right_base: Pt,
}

/// Unit direction and its perpendicular, or `None` for a zero-length tangent.
fn direction(tx: f64, ty: f64) -> Option<(f64, f64, f64, f64)> {
    let length = tx.hypot(ty);
    // No direction without length (or with NaN)
    if length.is_nan() || length <= 0.0 {
        return None;
    }
    let ux = tx / length;
    let uy = ty / length;
    Some((ux, uy, -uy, ux))
}

/// Original: `ComputeArrowCapPointsFromTangent` (Classic and Double heads).
pub fn compute_arrow_cap_points(tip: Pt, tangent: Pt, head_half_width: f64) -> Option<ArrowCapPoints> {
    // A degenerate arrow has no head
    let (ux, uy, px, py) = direction(tangent.x, tangent.y)?;
    let head_length = head_half_width * ARROW_HEAD_LENGTH_RATIO;
    let control_distance = head_half_width * ARROW_HEAD_BACK_CURVE_CONTROL_RATIO;
    let base_x = tip.x - head_length * ux;
    let base_y = tip.y - head_length * uy;
    Some(ArrowCapPoints {
        left_base: Pt {
            x: base_x + px * head_half_width,
            y: base_y + py * head_half_width,
        },
        right_base: Pt {
            x: base_x - px * head_half_width,
            y: base_y - py * head_half_width,
        },
        back_curve_control: Pt {
            x: tip.x - ux * control_distance,
            y: tip.y - uy * control_distance,
        },
        back_curve_depth: head_half_width * ARROW_HEAD_BACK_CURVE_DEPTH_RATIO,
    })
}

/// Original: `ComputeBasicArrowHeadPointsFromTangent` / `ComputeLineArrowHeadPointsFromTangent` (same math).
pub fn compute_triangle_head_points(tip: Pt, tangent: Pt, head_half_width: f64) -> Option<TwoBasePoints> {
    // A degenerate arrow has no head
    let (ux, uy, px, py) = direction(tangent.x, tangent.y)?;
    let head_length = head_half_width * ARROW_HEAD_LENGTH_RATIO;
    let base_x = tip.x - head_length * ux;
    let base_y = tip.y - head_length * uy;
    Some(TwoBasePoints {
        left_base: Pt {
            x: base_x + px * head_half_width,
            y: base_y + py * head_half_width,
        },
        right_base: Pt {
            x: base_x - px * head_half_width,
            y: base_y - py * head_half_width,
        },
    })
}

/// Wing width of the Modern head for a head size.
fn modern_wing_width(head_size: f64) -> f64 {
    head_size * 1.5 * (std::f64::consts::PI / 5.14).tan()
}

/// Points of the straight Modern arrow outline.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModernArrowPoints {
    /// Left end of the shaft at the head.
    pub shaft_end_left: Pt,
    /// Right end of the shaft at the head.
    pub shaft_end_right: Pt,
    /// Left wing.
    pub wing_left: Pt,
    /// Right wing.
    pub wing_right: Pt,
}

/// Original: `ComputeArrowPoints`: the straight Modern arrow outline.
pub fn compute_modern_arrow_points(start: Pt, end: Pt, head_size: f64) -> Option<ModernArrowPoints> {
    // A zero-length arrow has no outline
    let (ux, uy, px, py) = direction(end.x - start.x, end.y - start.y)?;
    let head_height = head_size * 2.5;
    let head_width_base = head_size * 1.5;
    let wing = modern_wing_width(head_size);
    let shaft = head_width_base * 0.25;
    let base_x = end.x - head_height * ux;
    let base_y = end.y - head_height * uy;
    Some(ModernArrowPoints {
        shaft_end_left: Pt {
            x: base_x + px * shaft,
            y: base_y + py * shaft,
        },
        shaft_end_right: Pt {
            x: base_x - px * shaft,
            y: base_y - py * shaft,
        },
        wing_left: Pt {
            x: base_x + px * wing,
            y: base_y + py * wing,
        },
        wing_right: Pt {
            x: base_x - px * wing,
            y: base_y - py * wing,
        },
    })
}

/// One drawing command of an arrow figure.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathCommand {
    /// Start a sub-path.
    Move(Pt),
    /// Straight segment.
    Line(Pt),
    /// Quadratic segment: control point, end point.
    Quad(Pt, Pt),
    /// Close the sub-path.
    Close,
}

/// A figure of an arrow: commands, or a dot for the degenerate arrow.
#[derive(Debug, Clone, PartialEq)]
pub struct ArrowFigure {
    /// Drawing commands.
    pub commands: Vec<PathCommand>,
    /// Set for the degenerate arrow: a filled circle of radius 2 at this point instead of commands.
    pub dot: Option<Pt>,
}

/// A figure from commands only.
fn figure(commands: Vec<PathCommand>) -> ArrowFigure {
    ArrowFigure { commands, dot: None }
}

/// Classic head: tip, left base, swept-back edge to the right base.
fn cap_figure(tip: Pt, cap: &ArrowCapPoints) -> ArrowFigure {
    figure(vec![
        PathCommand::Move(tip),
        PathCommand::Line(cap.left_base),
        PathCommand::Quad(cap.back_curve_control, cap.right_base),
        PathCommand::Close,
    ])
}

/// Closed triangle head.
fn triangle_figure(tip: Pt, head: &TwoBasePoints) -> ArrowFigure {
    figure(vec![
        PathCommand::Move(tip),
        PathCommand::Line(head.left_base),
        PathCommand::Line(head.right_base),
        PathCommand::Close,
    ])
}

/// Open V head.
fn open_head_figure(tip: Pt, head: &TwoBasePoints) -> ArrowFigure {
    figure(vec![
        PathCommand::Move(head.left_base),
        PathCommand::Line(tip),
        PathCommand::Line(head.right_base),
    ])
}

/// Rebuild addition: the Classic head of a freehand stroke, at its last point and pointing the way the stroke was heading.
/// The direction comes from a point about one head length back, not from the last two points, because a hand-drawn end is
/// jittery. `None` for a stroke too short to have a direction.
pub fn freehand_arrow_head(points: &[Pt], stroke_width: f64) -> Option<ArrowFigure> {
    let tip = *points.last()?;
    // Needs at least two points
    if points.len() < 2 {
        return None;
    }
    let half_width = stroke_width * FREEHAND_HEAD_HALF_WIDTH_RATIO;
    let reach = half_width * ARROW_HEAD_LENGTH_RATIO;
    let mut from: Option<Pt> = None;
    // Walk back from the end to the first point that is a head length away (or the start when the stroke is shorter)
    for candidate in points.iter().rev().skip(1) {
        // Skip points on top of the tip: they give no direction
        if candidate.x == tip.x && candidate.y == tip.y {
            continue;
        }
        from = Some(*candidate);
        // Far enough: the direction is stable
        if (tip.x - candidate.x).hypot(tip.y - candidate.y) >= reach {
            break;
        }
    }
    // Every point is the tip: no direction
    let from = from?;
    let cap = compute_arrow_cap_points(
        tip,
        Pt {
            x: tip.x - from.x,
            y: tip.y - from.y,
        },
        half_width,
    )?;
    Some(cap_figure(tip, &cap))
}

/// The 2 px dot drawn for a zero-length arrow.
fn dot_figure(start: Pt) -> ArrowFigure {
    ArrowFigure {
        commands: Vec::new(),
        dot: Some(start),
    }
}

/// Original: `CreateArrowGeometry`: the figures of an arrow of its style (straight or curved), for a head size of
/// `stroke_width * multiplier`. The shaft is stroked, the closed heads are filled and stroked with the same brush.
/// Anything that is not an arrow gives no figures.
pub fn arrow_figures(arrow: &Annotation) -> Vec<ArrowFigure> {
    // Only arrows have figures
    let Kind::Arrow { style, .. } = &arrow.kind else {
        return Vec::new();
    };
    let style = *style;
    let (start, end) = (arrow.start_point, arrow.end_point);
    let head_size = arrow.stroke_width * arrow_head_width_multiplier(style);
    let curved = has_curve(arrow);
    let chord = Pt {
        x: end.x - start.x,
        y: end.y - start.y,
    };
    // A bent shaft uses the curve tangents, a straight one the chord
    let end_tangent = if curved { tangent_at_end(arrow) } else { chord };
    let start_tangent = if curved { tangent_at_start(arrow) } else { chord };
    let body = if curved {
        figure(vec![
            PathCommand::Move(start),
            PathCommand::Quad(quadratic_control_point(arrow), end),
        ])
    } else {
        figure(vec![PathCommand::Move(start), PathCommand::Line(end)])
    };
    // Each style builds its own figures
    match style {
        // 1. Modern: one closed outline (it never curves)
        ArrowStyle::Modern => {
            // Degenerate: the 2 px dot
            let Some(p) = compute_modern_arrow_points(start, end, head_size) else {
                return vec![dot_figure(start)];
            };
            vec![figure(vec![
                PathCommand::Move(start),
                PathCommand::Line(p.shaft_end_left),
                PathCommand::Line(p.wing_left),
                PathCommand::Line(end),
                PathCommand::Line(p.wing_right),
                PathCommand::Line(p.shaft_end_right),
                PathCommand::Close,
            ])]
        }
        // 2. Basic and Line: shaft plus a triangle (filled) or an open V head
        ArrowStyle::Basic | ArrowStyle::Line => {
            // Degenerate: the 2 px dot
            let Some(head) = compute_triangle_head_points(end, end_tangent, head_size) else {
                return vec![dot_figure(start)];
            };
            // Basic arrows close the head, the others leave it open
            let head_figure = if style == ArrowStyle::Basic {
                triangle_figure(end, &head)
            } else {
                open_head_figure(end, &head)
            };
            vec![body, head_figure]
        }
        // 3. Classic and Double: shaft plus swept-back heads; Double adds one at the start pointing the other way
        ArrowStyle::Classic | ArrowStyle::Double => {
            // Degenerate: the 2 px dot
            let Some(end_cap) = compute_arrow_cap_points(end, end_tangent, head_size) else {
                return vec![dot_figure(start)];
            };
            let mut figures = vec![body];
            // Double: the start cap points away from the arrow
            if style == ArrowStyle::Double {
                let away = Pt {
                    x: -start_tangent.x,
                    y: -start_tangent.y,
                };
                // A start without direction simply has no cap
                if let Some(start_cap) = compute_arrow_cap_points(start, away, head_size) {
                    figures.push(cap_figure(start, &start_cap));
                }
            }
            figures.push(cap_figure(end, &end_cap));
            figures
        }
    }
}
