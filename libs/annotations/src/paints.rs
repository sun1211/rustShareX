//! Paints and dashes of the annotation visuals.
//!
//! Original: Avalonia shapes with `StrokeDashArray` / `StrokeLineCap` (`BorderStyleDashHelper`). Ported from:
//! `$TS .../editor/render/paints.ts`. `sx-raster` paints carry no dash pattern, so a dashed outline is split into its dashes
//! here and every dash is stroked as its own open path.

use sx_color::Rgba;
use sx_raster::{Paint, PaintStyle, Path, RasterError, StrokeCap, StrokeJoin, Surface};

use crate::types::{BorderStyle, Pt};

/// Original: `CreateStrokeDashArray`: Avalonia dash units are multiples of the stroke width; `None` for Solid.
pub fn dash_array(style: BorderStyle, stroke_width: f64) -> Option<Vec<f64>> {
    let unit = stroke_width.max(0.0);
    // Each named style repeats its on/off pattern; Solid has none
    match style {
        BorderStyle::Dash => Some(vec![3.0 * unit, unit]),
        BorderStyle::Dot => Some(vec![unit, unit]),
        BorderStyle::DashDot => Some(vec![3.0 * unit, unit, unit, unit]),
        BorderStyle::DashDotDot => Some(vec![3.0 * unit, unit, unit, unit, unit, unit]),
        BorderStyle::Solid => None,
    }
}

/// Original: `CreateStrokeLineCap`: solid lines have round caps, dashed ones flat caps.
pub fn line_cap(style: BorderStyle) -> StrokeCap {
    // Only Solid is round
    if style == BorderStyle::Solid {
        StrokeCap::Round
    } else {
        StrokeCap::Butt
    }
}

/// A flat anti-aliased fill.
pub fn fill_paint(color: Rgba) -> Paint {
    Paint {
        color,
        style: PaintStyle::Fill,
        anti_alias: true,
        ..Paint::default()
    }
}

/// An anti-aliased stroke with round joins and the cap of the border style (the dash pattern is applied by
/// [`stroke_polyline`], not by the paint).
pub fn stroke_paint(color: Rgba, width: f64, style: BorderStyle) -> Paint {
    Paint {
        color,
        style: PaintStyle::Stroke,
        stroke_width: width,
        join: StrokeJoin::Round,
        cap: line_cap(style),
        anti_alias: true,
        ..Paint::default()
    }
}

/// The most dashes one outline is split into.
const MAX_DASHES: usize = 100_000;

/// Splits a polyline into the "on" runs of a dash pattern that starts with an "on" run at the first point.
pub(crate) fn dash_polyline(points: &[Pt], closed: bool, pattern: &[f64]) -> Vec<Vec<Pt>> {
    let mut runs: Vec<Vec<Pt>> = Vec::new();
    // A pattern with no positive length would never advance
    if pattern.iter().all(|p| p.is_nan() || *p <= 0.0) || pattern.is_empty() {
        return runs;
    }
    let mut path: Vec<Pt> = points.to_vec();
    // A closed outline returns to its first point
    if let Some(first) = points.first().filter(|_| closed) {
        path.push(*first);
    }
    let mut index = 0usize;
    let mut remaining = pattern.first().copied().unwrap_or(0.0);
    let mut on = true;
    let mut current: Vec<Pt> = Vec::new();
    // Walk the segments, switching between on and off runs as the pattern is used up
    for pair in path.windows(2) {
        // Both ends of the segment
        let (Some(a), Some(b)) = (pair.first(), pair.get(1)) else {
            // A window always has two points; defensive skip
            continue;
        };
        let length = (b.x - a.x).hypot(b.y - a.y);
        // A zero-length segment adds nothing (and would not advance)
        if length.is_nan() || length <= 0.0 {
            continue;
        }
        let mut travelled = 0.0;
        // An "on" run starts at the beginning of the segment when the previous one continues
        if on && current.is_empty() {
            current.push(*a);
        }
        // Consume the segment piece by piece
        while travelled < length {
            // A pathological pattern (a hair-thin stroke on a huge path) stops at a sane number of dashes
            if runs.len() >= MAX_DASHES {
                return runs;
            }
            let step = remaining.min(length - travelled);
            travelled += step;
            remaining -= step;
            let t = travelled / length;
            let at = Pt {
                x: a.x + (b.x - a.x) * t,
                y: a.y + (b.y - a.y) * t,
            };
            // The pattern entry is used up: close the run or open the next one
            if remaining <= 1e-9 {
                // End of an "on" run: it is complete
                if on {
                    current.push(at);
                    runs.push(std::mem::take(&mut current));
                } else {
                    // End of an "off" run: the next "on" run starts here
                    current.push(at);
                }
                on = !on;
                index = (index + 1) % pattern.len();
                remaining = pattern.get(index).copied().unwrap_or(0.0);
                // A zero-length entry is skipped without moving
                if remaining.is_nan() || remaining <= 0.0 {
                    remaining = f64::MIN_POSITIVE;
                }
            } else if on {
                // The segment ends in the middle of an "on" run: the run continues with the next segment
                current.push(at);
            }
        }
        // The next segment starts after this one's end; an "off" run keeps no points
        if !on {
            current.clear();
        }
    }
    // A run that was still going at the end of the path is drawn as far as it got
    if on && current.len() > 1 {
        runs.push(current);
    }
    runs
}

/// Strokes a polyline (or closed outline) with the border style: one stroked path for Solid, one per dash otherwise.
pub(crate) fn stroke_polyline(
    surface: &mut Surface,
    points: &[Pt],
    closed: bool,
    color: Rgba,
    width: f64,
    style: BorderStyle,
) -> Result<(), RasterError> {
    let paint = stroke_paint(color, width, style);
    // Solid draws the whole polyline in one path
    let Some(pattern) = dash_array(style, width) else {
        let mut path = Path::new();
        // Replay the points
        for (i, p) in points.iter().enumerate() {
            // First point starts the path
            if i == 0 {
                path.move_to(p.x, p.y);
            } else {
                path.line_to(p.x, p.y);
            }
        }
        // A closed outline joins its ends
        if closed {
            path.close();
        }
        // Solid strokes need no dashing
        return surface.draw_path(&path, &paint);
    };
    // Dashed: each "on" run is its own open path
    for run in dash_polyline(points, closed, &pattern) {
        let mut path = Path::new();
        // Replay the run
        for (i, p) in run.iter().enumerate() {
            // First point starts the path
            if i == 0 {
                path.move_to(p.x, p.y);
            } else {
                path.line_to(p.x, p.y);
            }
        }
        surface.draw_path(&path, &paint)?;
    }
    Ok(())
}
