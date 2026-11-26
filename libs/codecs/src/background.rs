//! Compositing over an opaque colour.
//!
//! Original: `SkiaImageHelpers.FillBackground`. Ported from: `$TS packages/core/src/features/imaging/background.ts`.
// Channel products are at most 255 * 255 + 255 * 255 and fit u32; the buffer length is a multiple of 4 by `RgbaImage`.
#![allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]

use crate::error::CodecError;
use sx_raster::RgbaImage;

/// Draws `image` over the opaque colour `(r, g, b)`: `round((c*a + bg*(255-a)) / 255)` per channel, alpha forced to 255.
pub fn fill_background(image: &RgbaImage, color: [u8; 3]) -> Result<RgbaImage, CodecError> {
    let mut data = Vec::with_capacity(image.data().len());
    // Blend every pixel with the background by its alpha
    for pixel in image.data().chunks_exact(4) {
        let alpha = u32::from(pixel[3]);
        // Opaque pixels are copied exactly (the common case)
        if alpha == 255 {
            data.extend_from_slice(&[pixel[0], pixel[1], pixel[2], 255]);
            continue;
        }
        // +127 rounds the division by 255 to nearest (an exact half cannot occur because 255 is odd)
        for channel in 0..3 {
            let blended =
                (u32::from(pixel[channel]) * alpha + u32::from(color[channel]) * (255 - alpha) + 127) / 255;
            data.push(blended as u8);
        }
        data.push(255);
    }
    Ok(RgbaImage::new(image.width(), image.height(), data)?)
}
