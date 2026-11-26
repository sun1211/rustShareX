//! Smart eraser fill detection.
//!
//! Original: `SmartEraserAnnotation.ConfigureFill` / `PackColor` / `UnpackColor`. Ported from:
//! `$TS .../annotations/smart-eraser.ts`. The erased region is filled from its own edge when that edge is uniform across the
//! region, else with a solid colour.

use crate::behavior::get_bounds;
use crate::types::{Annotation, Kind, SmartEraserFillMode};
use sx_color::Rgba;
use sx_raster::RgbaImage;

/// Original: `PackColor`: ARGB in one unsigned 32-bit number.
pub fn pack_color(r: u8, g: u8, b: u8, a: u8) -> u32 {
    (u32::from(a) << 24) | (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b)
}

/// Original: `UnpackColor`.
pub fn unpack_color(color: u32) -> Rgba {
    Rgba {
        a: (color >> 24) as u8,
        r: (color >> 16) as u8,
        g: (color >> 8) as u8,
        b: color as u8,
    }
}

/// The packed pixel at `(x, y)`; outside the picture is transparent black.
fn pixel_at(image: &RgbaImage, x: u32, y: u32) -> u32 {
    let i = (y as usize * image.width() as usize + x as usize) * 4;
    // Out of range reads as zero instead of panicking
    match image.data().get(i..i + 4) {
        Some([r, g, b, a]) => pack_color(*r, *g, *b, *a),
        _ => 0,
    }
}

/// Picks the fill mode from the source pixels under the annotation: when the left and right edge columns match on every row the
/// region stretches horizontally (one pixel per row is kept); when the top and bottom rows match on every column it stretches
/// vertically; otherwise it is a solid colour. Anything but a smart eraser is returned unchanged.
pub fn configure_smart_eraser_fill(a: &Annotation, source: &RgbaImage) -> Annotation {
    let mut out = a.clone();
    // Only smart erasers have a fill mode
    if !matches!(a.kind, Kind::SmartEraser { .. }) {
        return out;
    }
    let (w, h) = (i64::from(source.width()), i64::from(source.height()));
    let bounds = get_bounds(a, None);
    // Clamp a coordinate into 0..max (a float-to-int cast saturates and maps NaN to 0)
    let clamp = |v: i64, max: i64| v.clamp(0, max - 1);
    let left = clamp(bounds.left.floor() as i64, w);
    let top = clamp(bounds.top.floor() as i64, h);
    let right = clamp(left.max(bounds.right.ceil() as i64 - 1), w) as u32;
    let bottom = clamp(top.max(bounds.bottom.ceil() as i64 - 1), h) as u32;
    let (left, top) = (left as u32, top as u32);
    // 1. Do the left and right edge columns match on every row?
    let columns_match = (top..=bottom).all(|y| pixel_at(source, left, y) == pixel_at(source, right, y));
    // Matching columns stretch horizontally, otherwise vertically
    let (mode, edge) = if columns_match {
        // Horizontal stretch: keep the left edge column, one packed pixel per row
        (
            SmartEraserFillMode::StretchHorizontally,
            Some(
                (top..=bottom)
                    .map(|y| pixel_at(source, left, y))
                    .collect::<Vec<_>>(),
            ),
        )
    // 2. Do the top and bottom edge rows match on every column?
    } else if (left..=right).all(|x| pixel_at(source, x, top) == pixel_at(source, x, bottom)) {
        // Vertical stretch: keep the top edge row, one packed pixel per column
        (
            SmartEraserFillMode::StretchVertically,
            Some(
                (left..=right)
                    .map(|x| pixel_at(source, x, top))
                    .collect::<Vec<_>>(),
            ),
        )
    // 3. Neither: a solid colour fill
    } else {
        (SmartEraserFillMode::SolidColor, None)
    };
    // Write the decision back
    if let Kind::SmartEraser {
        fill_mode,
        edge_pixels,
        ..
    } = &mut out.kind
    {
        *fill_mode = mode;
        *edge_pixels = edge;
    }
    out
}
