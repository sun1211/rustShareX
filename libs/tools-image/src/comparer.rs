//! Image comparer (original: `ImageComparisonService`): counts the pixels that are exactly equal and draws a black-and-white
//! difference preview (white = different or present in only one image).

use crate::geometry::Size;
use sx_raster::RgbaImage;

/// The editor window's preview cap and the comparison default.
pub const DEFAULT_DIFF_PREVIEW_DIMENSION: u32 = 2048;

/// Result of a comparison.
#[derive(Clone, Debug)]
pub struct ImageComparison {
    /// Opaque black picture with white where the images differ; at most the cap on the larger side.
    pub diff: RgbaImage,
    /// Pixels that are exactly equal.
    pub matching_pixels: u64,
    /// Pixels of the larger bounds.
    pub total_pixels: u64,
    /// 100 when there are no pixels.
    pub similarity_percentage: f64,
}

/// One straight channel times alpha, rounded to nearest without floating point.
fn premultiplied(channel: u8, alpha: u8) -> u8 {
    // (c * a + 127) / 255 never exceeds 255 for byte inputs
    u8::try_from((u32::from(channel) * u32::from(alpha) + 127) / 255).unwrap_or(u8::MAX)
}

/// The four premultiplied channels of the pixel starting at `index`.
fn premultiplied_pixel(data: &[u8], index: usize) -> Option<[u8; 4]> {
    let p = data.get(index..index + 4)?;
    Some([
        premultiplied(p[0], p[3]),
        premultiplied(p[1], p[3]),
        premultiplied(p[2], p[3]),
        p[3],
    ])
}

/// Ceiling division for the preview row mapping.
fn divide_round_up(value: usize, divisor: usize) -> usize {
    value.div_ceil(divisor)
}

/// Original: Compare. Pixels are compared as premultiplied 8-bit values (hidden colors of transparent pixels do not matter).
/// The area outside the overlap counts as different. The preview scales down when the larger side exceeds the cap; a
/// differing source pixel paints the preview pixel it maps to (`floor(x * preview_width / width)`). A zero cap gives `None`.
pub fn compare_images(
    image1: &RgbaImage,
    image2: &RgbaImage,
    max_diff_preview_dimension: u32,
) -> Option<ImageComparison> {
    // A zero cap is a programming error in the original
    if max_diff_preview_dimension == 0 {
        return None;
    }
    let (w1, h1) = (image1.width() as usize, image1.height() as usize);
    let (w2, h2) = (image2.width() as usize, image2.height() as usize);
    let width = w1.max(w2);
    let height = h1.max(h2);
    let common_width = w1.min(w2);
    let common_height = h1.min(h2);
    // The preview shrinks to the cap but never grows
    let scale = (f64::from(max_diff_preview_dimension) / width.max(height) as f64).min(1.0);
    let preview_width = ((width as f64 * scale).round() as usize).max(1);
    let preview_height = ((height as f64 * scale).round() as usize).max(1);
    // Opaque black to start with
    let mut diff = [0_u8, 0, 0, 255].repeat(preview_width * preview_height);
    let mut mark_white = |x: usize, y: usize| {
        // Paint one preview pixel white (alpha stays opaque)
        if let Some(pixel) = diff.get_mut((y * preview_width + x) * 4..(y * preview_width + x) * 4 + 4) {
            pixel.fill(255);
        }
    };
    // Columns right of the overlap are all white
    let first_extra_x = if common_width < width {
        common_width * preview_width / width
    } else {
        preview_width
    };
    let mut matching = 0_u64;
    // Each preview row covers a range of source rows
    for preview_y in 0..preview_height {
        let source_start = divide_round_up(preview_y * height, preview_height);
        let source_end = divide_round_up((preview_y + 1) * height, preview_height);
        // Rows that reach below the overlap are white across; otherwise only the columns right of the overlap
        if source_end > common_height {
            // Whole row
            for x in 0..preview_width {
                mark_white(x, preview_y);
            }
        } else {
            // Only the extra columns
            for x in first_extra_x..preview_width {
                mark_white(x, preview_y);
            }
        }
        // Compare the overlapping source rows of this preview row
        for source_y in source_start..source_end.min(common_height) {
            for x in 0..common_width {
                let a = premultiplied_pixel(image1.data(), (source_y * w1 + x) * 4);
                let b = premultiplied_pixel(image2.data(), (source_y * w2 + x) * 4);
                // Equal when all four premultiplied channels match
                if a.is_some() && a == b {
                    matching += 1;
                } else {
                    // Source columns map to preview columns
                    mark_white(x * preview_width / width, preview_y);
                }
            }
        }
    }
    let total = (width * height) as u64;
    let diff = RgbaImage::new(
        u32::try_from(preview_width).ok()?,
        u32::try_from(preview_height).ok()?,
        diff,
    )
    .ok()?;
    Some(ImageComparison {
        diff,
        matching_pixels: matching,
        total_pixels: total,
        similarity_percentage: matching as f64 * 100.0 / total as f64,
    })
}

/// Original: the result text color rule: exactly 100 % (within 0.0001) is green, anything else white.
pub fn is_identical(similarity_percentage: f64) -> bool {
    (similarity_percentage - 100.0).abs() < 0.0001
}

/// Original: `CreatePreviewBitmap` size: the larger side capped, rounded.
pub fn comparer_preview_size(width: u32, height: u32, cap: u32) -> Size {
    let largest = width.max(height);
    // Within the cap: unchanged
    if largest <= cap {
        return Size { width, height };
    }
    // Scale both sides by the same factor, never below one pixel
    let scale = f64::from(cap) / f64::from(largest);
    let scaled = |side: u32| ((f64::from(side) * scale).round() as u32).max(1);
    Size {
        width: scaled(width),
        height: scaled(height),
    }
}
