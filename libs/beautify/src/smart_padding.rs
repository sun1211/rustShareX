//! Smart padding: the uniform border around the content is cropped away before the frame padding is added.
//!
//! Original: `MainViewModel.EnsureSmartPaddingCache`. Ported from: `$TS packages/core/src/features/beautifier/smart-padding.ts`.
//! "Uniform" means within 30 per channel (alpha included) of the top-left pixel.

use sx_raster::RgbaImage;

/// Largest per-channel difference from the top-left pixel that still counts as border.
const TOLERANCE: u8 = 30;

/// Rows and columns to cut on each side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Insets {
    /// Columns cut on the left.
    pub left: u32,
    /// Rows cut on the top.
    pub top: u32,
    /// Columns cut on the right.
    pub right: u32,
    /// Rows cut on the bottom.
    pub bottom: u32,
}

/// The insets of the content box; all zero when the whole picture is one colour.
pub fn detect_smart_padding_insets(image: &RgbaImage) -> Insets {
    let (width, height) = (image.width() as usize, image.height() as usize);
    let data = image.data();
    // The reference colour is the top-left pixel (an image always has at least one pixel)
    let target = [data[0], data[1], data[2], data[3]];
    // Content pixel: any channel differs from the top-left pixel by more than the tolerance
    let is_content = |x: usize, y: usize| {
        let at = (y * width + x) * 4;
        (0..4).any(|c| data[at + c].abs_diff(target[c]) > TOLERANCE)
    };
    // The box starts empty: min at the far edge, max at the origin
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (width, height, 0usize, 0usize);
    // Scan each row from the left for its first content pixel, then from the right for its last
    for y in 0..height {
        // Left to right until the first content pixel
        let Some(first) = (0..width).find(|&x| is_content(x, y)) else {
            continue;
        };
        min_x = min_x.min(first);
        max_x = max_x.max(first);
        min_y = min_y.min(y);
        max_y = max_y.max(y);
        // The last content pixel of the row widens the box to the right (one exists: `first`)
        if let Some(last) = (0..width).rev().find(|&x| is_content(x, y)) {
            max_x = max_x.max(last);
        }
    }
    // No content at all: nothing to crop
    if min_x > max_x || min_y > max_y {
        return Insets::default();
    }
    Insets {
        left: min_x as u32,
        top: min_y as u32,
        right: (width - max_x - 1) as u32,
        bottom: (height - max_y - 1) as u32,
    }
}
