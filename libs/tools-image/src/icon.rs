//! Icon converter: one square entry per selected size, written as an ICO file.
//!
//! Original: `IconConverterService`. Ported from: `$TS packages/core/src/features/tools/icon-converter.ts`.

use crate::draw::{draw_image_rect, render_surface};
use crate::error::ToolError;
use crate::geometry::Rect;
use sx_codecs::{ICON_SIZES, IconBitDepth, encode_icon_entry, write_icon};
use sx_raster::{RgbaImage, Sampling};

/// The source scaled by `min(size / w, size / h)` and centred on a transparent square (bilinear).
fn resize_to_square(source: &RgbaImage, size: u32) -> Result<RgbaImage, ToolError> {
    let (w, h) = (f64::from(source.width()), f64::from(source.height()));
    let edge = f64::from(size);
    // The smaller ratio keeps the whole picture inside the square
    let scale = (edge / w).min(edge / h);
    let (dw, dh) = (w * scale, h * scale);
    let src = Rect {
        x: 0.0,
        y: 0.0,
        width: w,
        height: h,
    };
    let dst = Rect {
        x: (edge - dw) / 2.0,
        y: (edge - dh) / 2.0,
        width: dw,
        height: dh,
    };
    render_surface(size, size, |surface| {
        draw_image_rect(surface, source, src, dst, Sampling::Linear)
    })
}

/// Original: `ConvertToIcon`: sizes are de-duplicated and sorted; none, or one outside 16/32/48/64/128/256, is an error.
pub fn convert_to_icon(
    source: &RgbaImage,
    sizes: &[u32],
    bit_depth: IconBitDepth,
) -> Result<Vec<u8>, ToolError> {
    // At least one size must be chosen
    if sizes.is_empty() {
        return Err(ToolError::NoIconSize);
    }
    // Only the standard sizes can be written
    if let Some(bad) = sizes.iter().find(|s| !ICON_SIZES.contains(s)) {
        return Err(ToolError::UnsupportedIconSize(*bad));
    }
    let mut sorted = sizes.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    let mut entries = Vec::with_capacity(sorted.len());
    // One entry per size, ascending
    for size in sorted {
        entries.push(encode_icon_entry(&resize_to_square(source, size)?, bit_depth)?);
    }
    Ok(write_icon(&entries)?)
}
