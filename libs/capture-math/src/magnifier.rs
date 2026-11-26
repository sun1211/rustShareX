//! Magnifier maths of the region overlay (integer geometry; the overlay turns the rectangles into drawing).
//!
//! Original: `RegionCaptureWindow.UpdateMagnifier`, `NormalizeMagnifierPixelCount`, `MagnifierPixelGrid.Render`.
//! Ported from: `$TS features/capture/magnifier.ts`.

use crate::RgbaImage;
use sx_geometry::{Image, Rect};

/// Smallest magnifier size (DIP).
pub const MAGNIFIER_SIZE_MINIMUM: f64 = 50.0;
/// Largest magnifier size (DIP).
pub const MAGNIFIER_SIZE_MAXIMUM: f64 = 500.0;
/// Fewest magnified pixels per side.
pub const MAGNIFIER_PIXEL_COUNT_MINIMUM: i64 = 3;
/// Most magnified pixels per side.
pub const MAGNIFIER_PIXEL_COUNT_MAXIMUM: i64 = 35;
/// Smallest size of one magnified pixel in physical pixels.
pub const MAGNIFIER_PIXEL_SIZE_MINIMUM: f64 = 3.0;

/// The pixel count: odd (a centre pixel), at least 3, and small enough that each pixel is 3 physical pixels wide.
pub fn normalize_magnifier_pixel_count(requested: i64, magnifier_size: f64, render_scaling: f64) -> i64 {
    // A broken scale counts as 1
    let scale = if render_scaling.is_finite() && render_scaling > 0.0 {
        render_scaling
    } else {
        1.0
    };
    let size = magnifier_size.clamp(MAGNIFIER_SIZE_MINIMUM, MAGNIFIER_SIZE_MAXIMUM);
    // The largest count whose pixels still measure 3 physical pixels
    let size_limited = (size * scale / MAGNIFIER_PIXEL_SIZE_MINIMUM).floor() as i64;
    let mut maximum = size_limited.clamp(MAGNIFIER_PIXEL_COUNT_MINIMUM, MAGNIFIER_PIXEL_COUNT_MAXIMUM);
    // An even maximum drops to the odd number below it
    if maximum % 2 == 0 {
        maximum -= 1;
    }
    let mut count = requested.clamp(MAGNIFIER_PIXEL_COUNT_MINIMUM, maximum);
    // An even request moves to the next odd number (up when possible, else down)
    if count % 2 == 0 {
        count = if count < maximum { count + 1 } else { count - 1 };
    }
    count
}

/// The wheel changes the count by 2 (wheel up zooms in: fewer pixels).
pub fn magnifier_count_after_wheel(
    count: i64,
    wheel_delta_y: f64,
    magnifier_size: f64,
    render_scaling: f64,
) -> i64 {
    // Wheel up (positive) zooms in
    let step = if wheel_delta_y > 0.0 { -2 } else { 2 };
    normalize_magnifier_pixel_count(count + step, magnifier_size, render_scaling)
}

/// The `count × count` block around the pointer, with coordinates clamped to the image (never reads outside it).
pub fn sample_magnifier(image: &RgbaImage, center_x: i64, center_y: i64, count: usize) -> RgbaImage {
    let radius = (count / 2) as i64;
    let mut data = vec![0u8; count * count * 4];
    // An empty image has nothing to sample
    if image.width == 0 || image.height == 0 {
        return RgbaImage {
            width: count,
            height: count,
            data,
        };
    }
    // Each output pixel copies the (clamped) source pixel at its offset from the centre
    // Rows, then columns of the output block
    for y in 0..count {
        let source_y = (center_y + y as i64 - radius).clamp(0, image.height as i64 - 1) as usize;
        // Columns of this row
        for x in 0..count {
            let source_x = (center_x + x as i64 - radius).clamp(0, image.width as i64 - 1) as usize;
            let from = (source_y * image.width + source_x) * 4;
            let to = (y * count + x) * 4;
            // Copy the four channels; a short buffer leaves the pixel transparent
            if let (Some(src), Some(dst)) = (image.data.get(from..from + 4), data.get_mut(to..to + 4)) {
                dst.copy_from_slice(src);
            }
        }
    }
    RgbaImage {
        width: count,
        height: count,
        data,
    }
}

/// The drawing of the grid as whole physical-pixel rectangles.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct MagnifierGridLayout {
    /// The four tinted bars that point at the centre cell (left, right, top, bottom).
    pub accent_bars: Vec<Rect<Image>>,
    /// One-pixel lines between cells: a vertical then a horizontal one per boundary.
    pub grid_lines: Vec<Rect<Image>>,
    /// Outline of the centre cell in black (four edges).
    pub black_outline: Vec<Rect<Image>>,
    /// The white outline one pixel inside it.
    pub white_outline: Vec<Rect<Image>>,
}

/// `(int)Math.Round(v, MidpointRounding.AwayFromZero)`.
fn snap(value: f64) -> f64 {
    value.signum() * value.abs().round()
}

/// A rectangle from edges; `None` when it would be empty.
fn rect(left: f64, top: f64, right: f64, bottom: f64) -> Option<Rect<Image>> {
    // Degenerate edges draw nothing
    if right <= left || bottom <= top {
        return None;
    }
    Some(Rect::new(left, top, right - left, bottom - top))
}

/// One-pixel-thick outline as four edge rectangles.
fn outline(left: f64, top: f64, right: f64, bottom: f64) -> Vec<Rect<Image>> {
    // A degenerate outline draws nothing
    if right <= left || bottom <= top {
        return Vec::new();
    }
    [
        rect(left, top, right, top + 1.0),
        rect(left, bottom - 1.0, right, bottom),
        rect(left, top + 1.0, left + 1.0, bottom - 1.0),
        rect(right - 1.0, top + 1.0, right, bottom - 1.0),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// `MagnifierPixelGrid.Render`: `origin` is the control's top-left in physical pixels, `width`/`height` its size in
/// DIP and `scale` the render scaling.
pub fn layout_magnifier_grid(
    count: usize,
    width: f64,
    height: f64,
    scale: f64,
    origin_x: f64,
    origin_y: f64,
) -> MagnifierGridLayout {
    let n = count.max(1) as f64;
    // Nothing to draw for an empty control
    if width <= 0.0 || height <= 0.0 {
        return MagnifierGridLayout::default();
    }
    // A broken scale counts as 1
    let s = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    // Outer box in physical pixels
    let left = snap(origin_x);
    let top = snap(origin_y);
    let right = snap(origin_x + width * s);
    let bottom = snap(origin_y + height * s);
    // The centre cell
    let center_index = (n / 2.0).trunc();
    let mut center_left = snap(origin_x + center_index * width * s / n);
    let mut center_top = snap(origin_y + center_index * height * s / n);
    let center_right = snap(origin_x + (center_index + 1.0) * width * s / n);
    let center_bottom = snap(origin_y + (center_index + 1.0) * height * s / n);
    // Tinted bars along the centre row and column, stopping one pixel short of the opposite grid line
    let accent_bars = [
        rect(left, center_top, center_left, center_bottom - 1.0),
        rect(center_right, center_top, right, center_bottom - 1.0),
        rect(center_left, top, center_right - 1.0, center_top),
        rect(center_left, center_bottom, center_right - 1.0, bottom),
    ]
    .into_iter()
    .flatten()
    .collect();
    let mut grid_lines = Vec::new();
    // One vertical and one horizontal line per inner cell boundary, on the pixel before the boundary
    for index in 1..count.max(1) {
        let i = index as f64;
        let x = snap(origin_x + i * width * s / n);
        let y = snap(origin_y + i * height * s / n);
        grid_lines.extend(rect(x - 1.0, top, x, bottom));
        grid_lines.extend(rect(left, y - 1.0, right, y));
    }
    // The outline starts on the grid line pixel too, like the legacy magnifier
    center_left -= 1.0;
    center_top -= 1.0;
    MagnifierGridLayout {
        accent_bars,
        grid_lines,
        black_outline: outline(center_left, center_top, center_right, center_bottom),
        white_outline: outline(
            center_left + 1.0,
            center_top + 1.0,
            center_right - 1.0,
            center_bottom - 1.0,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(x: f64, y: f64, w: f64, h: f64) -> Rect<Image> {
        Rect::new(x, y, w, h)
    }

    /// Covers: [F-RGN-17]
    #[test]
    fn normalizes_the_pixel_count_to_an_odd_number_in_range() {
        // Ported: capture.test.ts "normalizes the magnifier pixel count"
        assert_eq!(normalize_magnifier_pixel_count(15, 200.0, 1.0), 15);
        assert_eq!(normalize_magnifier_pixel_count(16, 200.0, 1.0), 17);
        assert_eq!(normalize_magnifier_pixel_count(1, 200.0, 1.0), 3);
        // 100 DIP at scale 1 fits 33 pixels of 3 px; a request of 99 is cut to 33 (odd)
        assert_eq!(normalize_magnifier_pixel_count(99, 100.0, 1.0), 33);
        // 50 DIP at 1.0 gives a maximum of 16, which drops to 15; an even request at the maximum goes down
        assert_eq!(normalize_magnifier_pixel_count(16, 50.0, 1.0), 15);
        // The count never exceeds 35
        assert_eq!(normalize_magnifier_pixel_count(99, 500.0, 2.0), 35);
        // A broken scale counts as 1
        assert_eq!(normalize_magnifier_pixel_count(15, 200.0, f64::NAN), 15);
        assert_eq!(normalize_magnifier_pixel_count(15, 200.0, 0.0), 15);
    }

    /// Covers: [F-RGN-17]
    #[test]
    fn the_wheel_changes_the_count_by_two() {
        assert_eq!(magnifier_count_after_wheel(15, 120.0, 200.0, 1.0), 13);
        assert_eq!(magnifier_count_after_wheel(15, -120.0, 200.0, 1.0), 17);
        // Boundary: stays at the minimum
        assert_eq!(magnifier_count_after_wheel(3, 120.0, 200.0, 1.0), 3);
    }

    /// Covers: [F-RGN-17]
    #[test]
    fn samples_a_block_clamped_to_the_image() {
        // Ported: capture.test.ts "samples the magnifier block with clamped coordinates"
        let mut data = Vec::new();
        // 2×2 image with pixel values 1..4 in the red channel
        for v in 1..=4u8 {
            data.extend([v, 0, 0, 255]);
        }
        let image = RgbaImage {
            width: 2,
            height: 2,
            data,
        };
        let block = sample_magnifier(&image, 0, 0, 3);
        let reds: Vec<u8> = block.data.chunks(4).map(|p| p[0]).collect();
        // Top-left corner: rows and columns before the image repeat the edge
        assert_eq!(reds, [1, 1, 2, 1, 1, 2, 3, 3, 4]);
        // Edge: an empty image yields a transparent block
        let empty = RgbaImage {
            width: 0,
            height: 0,
            data: Vec::new(),
        };
        assert!(sample_magnifier(&empty, 0, 0, 3).data.iter().all(|b| *b == 0));
    }

    /// Covers: [F-RGN-17]
    #[test]
    fn lays_out_the_grid() {
        // Ported: capture.test.ts "lays out the magnifier grid in whole physical pixels"
        let layout = layout_magnifier_grid(5, 100.0, 100.0, 1.0, 10.0, 20.0);
        // First boundary at 10+20 = 30, so the vertical line occupies pixel 29
        assert_eq!(layout.grid_lines[0], r(29.0, 20.0, 1.0, 100.0));
        assert_eq!(layout.grid_lines[1], r(10.0, 39.0, 100.0, 1.0));
        // 4 boundaries, 2 lines each
        assert_eq!(layout.grid_lines.len(), 8);
        assert_eq!(layout.accent_bars.len(), 4);
        assert_eq!(layout.black_outline.len(), 4);
        assert_eq!(layout.white_outline.len(), 4);
        // Edge: an empty control draws nothing
        assert_eq!(
            layout_magnifier_grid(5, 0.0, 100.0, 1.0, 0.0, 0.0),
            MagnifierGridLayout::default()
        );
    }
}
