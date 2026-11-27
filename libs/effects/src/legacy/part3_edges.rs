//! Legacy filters Slice, TornEdge and WaveEdge (legacy effects 38, 40 and 41 of the sorted list).
//!
//! Original: `ShareX.ImageEffectsLib/Filters/{Slice,TornEdge,WaveEdge}.cs` over `SkiaImageHelpers.{Slice,TornEdges,WavyEdges}`
//! and `SkiaDrawing.FillClosedCurve`. Ported from: `$TS image-effects/legacy/filters.ts`.
//! Deviation: the random numbers come from the context (`Random.Shared` of the original when the context has none); a slice
//! at the bottom is clipped to the picture instead of reading beyond it.

use super::part3_support::{Definition, define, prop};
use crate::filters::common::{Canvas, Rand, rect};
use crate::helpers::{read_bool, read_int, read_sides};
use crate::{EffectCategory, EffectContext, EffectError, ImageEffect, LegacyKind, number_value};
use std::collections::HashSet;
use std::f64::consts::PI;
use std::sync::Arc;
use sx_raster::{Image, Paint, Path, RgbaImage, Sampling, Shader, TileMode};
use sx_sharex_json::{Object, Value};

/// `ImageSides` flags of the original.
const TOP: i64 = 1;
/// `ImageSides.Bottom`.
const BOTTOM: i64 = 2;
/// `ImageSides.Left`.
const LEFT: i64 = 4;
/// `ImageSides.Right`.
const RIGHT: i64 = 8;

/// Original: `RandomFast.Next(min, max)` — both bounds inclusive.
fn random_fast(random: &Rand, min: i64, max: i64) -> i64 {
    // A single possible value needs no random number
    if min == max {
        return min;
    }
    min + (random.next() * (max - min + 1) as f64).floor() as i64
}

/// Original: `SkiaImageHelpers.Slice` — horizontal strips of random heights shifted sideways by random amounts.
fn slice(image: &RgbaImage, values: &Object, context: &EffectContext) -> Result<RgbaImage, EffectError> {
    let random = Rand::new(context);
    // 1. Heights are at least 1; every pair is ordered min <= max
    let height_a = read_int(values, "MinSliceHeight", 10).max(1);
    let height_b = read_int(values, "MaxSliceHeight", 100).max(1);
    let (min_height, max_height) = (height_a.min(height_b), height_a.max(height_b));
    let shift_a = read_int(values, "MinSliceShift", 0);
    let shift_b = read_int(values, "MaxSliceShift", 10);
    let (min_shift, max_shift) = (shift_a.min(shift_b), shift_a.max(shift_b));
    let (width, height) = (image.width() as usize, image.height() as usize);
    let source = Image::from_rgba(image)?;
    let mut canvas = Canvas::new(width, height)?;
    let mut y = 0usize;
    // 2. Walk down the picture one random-height slice at a time
    while y < height {
        let slice_height = random_fast(&random, min_height, max_height) as usize;
        // RandomFast.Next(1) is 0 or 1: 0 shifts left, 1 shifts right
        let x = if random_fast(&random, 0, 1) == 0 {
            random_fast(&random, -max_shift, -min_shift)
        } else {
            random_fast(&random, min_shift, max_shift)
        };
        // The last slice only covers what is left of the picture
        let visible = slice_height.min(height - y);
        canvas.surface.draw_image_rect(
            &source,
            rect(0.0, y as f64, width as f64, visible as f64),
            rect(x as f64, y as f64, width as f64, visible as f64),
            Sampling::Nearest,
            None,
        )?;
        y += slice_height;
    }
    canvas.finish()
}

/// Original: `FillClosedCurve` / `FillPolygon` with the picture as the texture brush, on a transparent canvas of the same size.
fn fill_textured(image: &RgbaImage, points: &[(i64, i64)], curved: bool) -> Result<RgbaImage, EffectError> {
    let mut canvas = Canvas::new(image.width() as usize, image.height() as usize)?;
    let mut path = Path::new();
    let n = points.len();
    let at = |i: usize| -> (f64, f64) {
        points
            .get(i % n.max(1))
            .map_or((0.0, 0.0), |&(x, y)| (x as f64, y as f64))
    };
    // A transparent canvas is left when there is no outline.
    let Some(&(first_x, first_y)) = points.first() else {
        // No outline: the canvas stays transparent
        return canvas.finish();
    };
    path.move_to(first_x as f64, first_y as f64);
    // Curved outlines are closed cardinal curves: cubic segments with control points from the neighbours
    if curved && n >= 3 {
        // One cubic segment per outline point.
        for i in 0..n {
            let (prev, cur, next, after) = (at(i + n - 1), at(i), at(i + 1), at(i + 2));
            path.cubic_to(
                cur.0 + (next.0 - prev.0) / 6.0,
                cur.1 + (next.1 - prev.1) / 6.0,
                next.0 - (after.0 - cur.0) / 6.0,
                next.1 - (after.1 - cur.1) / 6.0,
                next.0,
                next.1,
            );
        }
    } else {
        // Polygon: straight segments
        for &(x, y) in points.iter().skip(1) {
            path.line_to(x as f64, y as f64);
        }
    }
    path.close();
    let paint = Paint {
        shader: Some(Shader::image(
            &Image::from_rgba(image)?,
            TileMode::Repeat,
            Sampling::Nearest,
        )?),
        ..Paint::default()
    };
    canvas.path(&path, &paint)?;
    canvas.finish()
}

/// Original: `SkiaImageHelpers.TornEdges` — a jagged outline of random depth on the chosen sides.
fn torn_edge(image: &RgbaImage, values: &Object, context: &EffectContext) -> Result<RgbaImage, EffectError> {
    let depth = read_int(values, "Depth", 15);
    let range = read_int(values, "Range", 20);
    let sides = read_sides(values, "Sides", 15);
    let curved = read_bool(values, "CurvedEdges", true);
    let (width, height) = (i64::from(image.width()), i64::from(image.height()));
    // 1. Nothing to tear
    if depth < 1 || range < 1 || sides == 0 {
        return Ok(image.clone());
    }
    let (horizontal, vertical) = (width / range, height / range);
    // 2. Too small for even two tears on either axis
    if horizontal < 2 && vertical < 2 {
        return Ok(image.clone());
    }
    let random = Rand::new(context);
    let jag = || random_fast(&random, 0, depth);
    let (tear_h, tear_v) = (horizontal > 1, vertical > 1);
    let mut points: Vec<(i64, i64)> = Vec::new();
    // 3. Top edge, left to right (or the straight corner points when the top is not torn)
    if sides & TOP != 0 && tear_h {
        let start = if sides & LEFT != 0 && tear_v { depth } else { 0 };
        let end = if sides & RIGHT != 0 && tear_v {
            width - depth
        } else {
            width
        };
        let mut x = start;
        // One point per tear step
        while x < end {
            points.push((x, jag()));
            x += range;
        }
    } else {
        points.extend([(0, 0), (width, 0)]);
    }
    // 4. Right edge, top to bottom
    if sides & RIGHT != 0 && tear_v {
        let start = if sides & TOP != 0 && tear_h { depth } else { 0 };
        let end = if sides & BOTTOM != 0 && tear_h {
            height - depth
        } else {
            height
        };
        let mut y = start;
        // One point per tear step
        while y < end {
            points.push((width - depth + jag(), y));
            y += range;
        }
    } else {
        points.extend([(width, 0), (width, height)]);
    }
    // 5. Bottom edge, right to left; the step snaps to the previous multiple of the range
    if sides & BOTTOM != 0 && tear_h {
        let start = if sides & RIGHT != 0 && tear_v {
            width - depth
        } else {
            width
        };
        // The left edge starts inset only when the vertical edge is torn.
        let end = if sides & LEFT != 0 && tear_v { depth } else { 0 };
        let mut x = start;
        // Walk back one range at a time
        while x >= end {
            points.push((x, height - depth + jag()));
            x = (x / range - 1) * range;
        }
    } else {
        points.extend([(width, height), (0, height)]);
    }
    // 6. Left edge, bottom to top
    if sides & LEFT != 0 && tear_v {
        let start = if sides & BOTTOM != 0 && tear_h {
            height - depth
        } else {
            height
        };
        // The top edge starts inset only when the horizontal edge is torn.
        let end = if sides & TOP != 0 && tear_h { depth } else { 0 };
        let mut y = start;
        // Walk back one range at a time
        while y >= end {
            points.push((jag(), y));
            y = (y / range - 1) * range;
        }
    } else {
        points.extend([(0, height), (0, 0)]);
    }
    // 7. Duplicate points are dropped (Distinct), keeping the first occurrence
    let mut seen = HashSet::new();
    points.retain(|point| seen.insert(*point));
    fill_textured(image, &points, curved)
}

/// Original: the cosine ease from 0 to `d` over `max` pixels, truncated to an int.
fn wave(t: i64, max: i64, d: i64) -> i64 {
    (((1.0 - (t as f64 * PI / max as f64).cos()) * d as f64) / 2.0) as i64
}

/// The last point of the outline so far.
fn last_point(points: &[(i64, i64)]) -> (i64, i64) {
    points.last().copied().unwrap_or((0, 0))
}

/// Original: `SkiaImageHelpers.WavyEdges` — a cosine wave outline on the chosen sides.
fn wave_edge(image: &RgbaImage, values: &Object, _context: &EffectContext) -> Result<RgbaImage, EffectError> {
    let depth = read_int(values, "Depth", 15);
    let range = read_int(values, "Range", 20);
    let sides = read_sides(values, "Sides", 15);
    let (width, height) = (i64::from(image.width()), i64::from(image.height()));
    // 1. Nothing to wave
    if depth < 1 || range < 1 || sides == 0 {
        return Ok(image.clone());
    }
    // 2. Odd wave counts so the wave starts and ends on the same phase
    let horizontal_count = (((width / range + 1) / 2) * 2).max(2) - 1;
    let vertical_count = (((height / range + 1) / 2) * 2).max(2) - 1;
    let (horizontal_range, vertical_range) = (width / horizontal_count, height / vertical_count);
    let step = (range / depth).clamp(1, 10);
    let mut points: Vec<(i64, i64)> = Vec::new();
    // 3. Top edge
    if sides & TOP != 0 {
        let start = if sides & LEFT != 0 { depth } else { 0 };
        let end = if sides & RIGHT != 0 { width - depth } else { width };
        let mut x = start;
        // Sample the wave every `step` pixels
        while x < end {
            points.push((x, wave(x, horizontal_range, depth)));
            x += step;
        }
        points.push((end, wave(end, horizontal_range, depth)));
    } else {
        points.push((0, 0));
    }
    // 4. Right edge
    if sides & RIGHT != 0 {
        let start = if sides & TOP != 0 { depth } else { 0 };
        let end = if sides & BOTTOM != 0 {
            height - depth
        } else {
            height
        };
        let mut y = start;
        // Sample the wave every `step` pixels
        while y < end {
            points.push((width - depth + wave(y, vertical_range, depth), y));
            y += step;
        }
        points.push((width - depth + wave(end, vertical_range, depth), end));
    } else {
        points.push((width, last_point(&points).1));
    }
    // 5. Bottom edge, right to left
    if sides & BOTTOM != 0 {
        let start = if sides & RIGHT != 0 { width - depth } else { width };
        let end = if sides & LEFT != 0 { depth } else { 0 };
        let mut x = start;
        // Sample the wave every `step` pixels
        while x >= end {
            points.push((x, height - depth + wave(x, horizontal_range, depth)));
            x -= step;
        }
        points.push((end, height - depth + wave(end, horizontal_range, depth)));
    } else {
        points.push((last_point(&points).0, height));
    }
    // 6. Left edge, bottom to top
    if sides & LEFT != 0 {
        let start = if sides & BOTTOM != 0 {
            height - depth
        } else {
            height
        };
        // The top edge starts inset when it is waved.
        let end = if sides & TOP != 0 { depth } else { 0 };
        let mut y = start;
        // Sample the wave every `step` pixels
        while y >= end {
            points.push((wave(y, vertical_range, depth), y));
            y -= step;
        }
        points.push((wave(end, vertical_range, depth), end));
    } else {
        points.push((0, last_point(&points).1));
    }
    // 7. Without a torn top the first point snaps to the last point's x on the top line
    if sides & TOP == 0 {
        let x = last_point(&points).0;
        // Replace the first point only when the outline has one.
        if let Some(first) = points.first_mut() {
            *first = (x, 0);
        }
    }
    fill_textured(image, &points, false)
}

/// Legacy effects Slice, TornEdge and WaveEdge.
pub(crate) fn effects() -> Vec<Arc<dyn ImageEffect>> {
    let int = |key: &str, default: i64, text: Option<&str>| {
        prop(LegacyKind::Int, key, number_value(default as f64), text)
    };
    let sides = || int("Sides", 15, Some("Flags: Top=1, Bottom=2, Left=4, Right=8"));
    vec![
        define(
            EffectCategory::Filters,
            Definition {
                type_name: "Slice",
                name: "Slice",
                description: "Cuts the picture into horizontal slices and shifts them sideways.",
                parameters: vec![
                    int("MinSliceHeight", 10, None),
                    int("MaxSliceHeight", 100, None),
                    int("MinSliceShift", 0, None),
                    int("MaxSliceShift", 10, None),
                ],
                apply: Arc::new(slice),
            },
        ),
        define(
            EffectCategory::Filters,
            Definition {
                type_name: "TornEdge",
                name: "Torn edge",
                description: "Torn paper edges.",
                parameters: vec![
                    int("Depth", 15, None),
                    int("Range", 20, None),
                    sides(),
                    prop(LegacyKind::Flag, "CurvedEdges", Value::Bool(true), None),
                ],
                apply: Arc::new(torn_edge),
            },
        ),
        define(
            EffectCategory::Filters,
            Definition {
                type_name: "WaveEdge",
                name: "Wave edge",
                description: "Wavy edges.",
                parameters: vec![int("Depth", 15, None), int("Range", 20, None), sides()],
                apply: Arc::new(wave_edge),
            },
        ),
    ]
}
