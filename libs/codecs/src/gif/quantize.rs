//! GIF quality dispatch.
//!
//! Original: `ImageHelpers.SaveGIF` quality switch. Ported from: `$TS packages/core/src/formats/image/gif/quantize.ts`.

use super::frame_quantizer::quantize_adaptive;
use super::indexed::IndexedImage;
use super::octree::quantize_octree;
use super::palette::quantize_grayscale;
use super::writer::save_gif;
use crate::error::CodecError;
use sx_raster::RgbaImage;

/// Quantises by the `GIFQuality` name: "Adaptive", "Grayscale", "Bit4" (15 colours) or anything else (octree, 255 colours).
pub fn quantize_image(image: &RgbaImage, quality: &str) -> Result<IndexedImage, CodecError> {
    // Each quality name selects its quantiser
    match quality {
        "Adaptive" => quantize_adaptive(image),
        "Grayscale" => quantize_grayscale(image),
        "Bit4" => quantize_octree(image, 15, 4),
        _ => quantize_octree(image, 255, 4),
    }
}

/// Quantises and writes a one-frame GIF.
pub fn encode_gif(image: &RgbaImage, quality: &str) -> Result<Vec<u8>, CodecError> {
    save_gif(&quantize_image(image, quality)?)
}
