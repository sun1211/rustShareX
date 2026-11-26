//! Quantisation against a fixed palette, and the grayscale quantiser.
//!
//! Original: `PaletteQuantizer` and `GrayscaleQuantizer`. Ported from: `$TS packages/core/src/formats/image/gif/palette-quantizer.ts`.
// Colour channels are 8-bit values and squared distances stay far below i64::MAX; the palette is padded to 256 entries so
// indexing by a u8 is in range.
#![allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]

use std::collections::HashMap;

use super::indexed::{GifColor, IndexedImage};
use crate::error::CodecError;
use sx_raster::RgbaImage;

/// Maps every pixel to its nearest entry of `colors` (squared RGB distance, first best wins). Fully transparent pixels take
/// the first palette entry with alpha 0 (index 0 when there is none). The palette is padded to 256 entries with opaque black.
pub fn quantize_to_palette(image: &RgbaImage, colors: &[GifColor]) -> Result<IndexedImage, CodecError> {
    // A GIF palette holds 256 entries at most
    if colors.len() > 256 {
        return Err(CodecError::out_of_range("palette", "colour count (256 at most)"));
    }
    let mut palette = vec![
        GifColor {
            r: 0,
            g: 0,
            b: 0,
            a: 255
        };
        256
    ];
    // Copy the caller's colours over the padding
    for (slot, color) in palette.iter_mut().zip(colors) {
        *slot = *color;
    }
    let transparent = colors.iter().position(|c| c.a == 0).unwrap_or(0);
    let mut cache: HashMap<u32, u8> = HashMap::new();
    let mut indices = Vec::with_capacity(image.data().len() / 4);
    // Resolve every pixel, remembering answers per ARGB value
    for p in image.data().chunks_exact(4) {
        let key =
            u32::from(p[2]) | (u32::from(p[1]) << 8) | (u32::from(p[0]) << 16) | (u32::from(p[3]) << 24);
        // Reuse an earlier answer for the same colour
        if let Some(index) = cache.get(&key) {
            indices.push(*index);
            continue;
        }
        // Fully transparent pixels take the transparent entry, others the nearest colour
        let index = if p[3] == 0 {
            transparent as u8
        } else {
            let mut best = 0usize;
            let mut best_distance = i64::MAX;
            // Nearest colour by squared RGB distance
            for (i, color) in colors.iter().enumerate() {
                let dr = i64::from(p[0]) - i64::from(color.r);
                let dg = i64::from(p[1]) - i64::from(color.g);
                let db = i64::from(p[2]) - i64::from(color.b);
                let distance = dr * dr + dg * dg + db * db;
                // Strictly smaller wins, so the first best match is kept
                if distance < best_distance {
                    best_distance = distance;
                    best = i;
                }
                // An exact match cannot be beaten
                if distance == 0 {
                    break;
                }
            }
            best as u8
        };
        cache.insert(key, index);
        indices.push(index);
    }
    IndexedImage::new(image.width(), image.height(), indices, palette)
}

/// Original: `GrayscaleQuantizer`: 256 grays, index = rounded luma, alpha ignored.
pub fn quantize_grayscale(image: &RgbaImage) -> Result<IndexedImage, CodecError> {
    let palette = (0..=255u8)
        .map(|i| GifColor {
            r: i,
            g: i,
            b: i,
            a: 255,
        })
        .collect();
    let indices = image
        .data()
        .chunks_exact(4)
        .map(|p| (0.299 * f64::from(p[0]) + 0.587 * f64::from(p[1]) + 0.114 * f64::from(p[2]) + 0.5) as u8)
        .collect();
    IndexedImage::new(image.width(), image.height(), indices, palette)
}
