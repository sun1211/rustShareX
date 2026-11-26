//! BMP writer: 24-bit uses a BITMAPINFOHEADER, 32-bit a BITMAPV4HEADER with channel masks so decoders keep the alpha.
//!
//! Original: `SkiaImageHelpers.SaveBMP`. Ported from: `$TS packages/core/src/formats/image/bmp.ts`.
// Offsets come from the image size `RgbaImage` already validated (at most 2^28 pixels), so the sums stay far below `usize::MAX`.
#![allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]

use crate::png::has_transparency;
use sx_raster::RgbaImage;

/// Original `BMPBitDepth`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BmpBitDepth {
    /// 32-bit only when something is transparent.
    Automatic,
    /// 32-bit with alpha.
    Bit32,
    /// 24-bit, no alpha (the original default).
    #[default]
    Bit24,
}

/// Encodes a picture as a bottom-up BMP.
pub fn encode_bmp(image: &RgbaImage, depth: BmpBitDepth) -> Vec<u8> {
    // 1. Alpha is kept for 32-bit, and for Automatic only when the image really has transparent pixels
    let alpha = match depth {
        BmpBitDepth::Bit32 => true,
        BmpBitDepth::Automatic => has_transparency(image),
        BmpBitDepth::Bit24 => false,
    };
    // 32-bit rows carry 4 bytes per pixel, 24-bit rows 3
    let bytes_per_pixel = if alpha { 4 } else { 3 };
    let width = image.width() as usize;
    let height = image.height() as usize;
    // 2. Rows are padded to a multiple of 4 bytes
    let stride = (width * bytes_per_pixel).div_ceil(4) * 4;
    // The V4 header (108 bytes) is only needed for the alpha masks; plain 24-bit uses the 40-byte info header
    let header_size: usize = if alpha { 108 } else { 40 };
    let pixel_offset = 14 + header_size;
    let pixel_size = stride * height;
    let mut out = vec![0u8; pixel_offset + pixel_size];
    // 3. File header: "BM", total size, reserved, offset of the pixels
    out[0..2].copy_from_slice(&0x4d42u16.to_le_bytes());
    let total = (out.len() as u32).to_le_bytes();
    out[2..6].copy_from_slice(&total);
    out[10..14].copy_from_slice(&(pixel_offset as u32).to_le_bytes());
    // 4. Info header: size, width, height (positive = bottom-up), planes, bits, compression (3 = BI_BITFIELDS for V4), image size, 96 dpi
    out[14..18].copy_from_slice(&(header_size as u32).to_le_bytes());
    out[18..22].copy_from_slice(&image.width().to_le_bytes());
    out[22..26].copy_from_slice(&image.height().to_le_bytes());
    out[26..28].copy_from_slice(&1u16.to_le_bytes());
    out[28..30].copy_from_slice(&((bytes_per_pixel * 8) as u16).to_le_bytes());
    // Compression: BI_BITFIELDS (3) with masks for V4, BI_RGB (0) otherwise
    out[30..34].copy_from_slice(&(if alpha { 3u32 } else { 0 }).to_le_bytes());
    out[34..38].copy_from_slice(&(pixel_size as u32).to_le_bytes());
    out[38..42].copy_from_slice(&3780u32.to_le_bytes());
    out[42..46].copy_from_slice(&3780u32.to_le_bytes());
    // 5. V4 only: red/green/blue/alpha masks and the sRGB colour-space tag; endpoints and gamma stay zero
    if alpha {
        // One 4-byte little-endian field per mask / tag
        for (at, value) in [
            (54, 0x00ff_0000u32),
            (58, 0x0000_ff00),
            (62, 0x0000_00ff),
            (66, 0xff00_0000),
            (70, 0x7352_4742),
        ] {
            out[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
    }
    // 6. Pixel rows go bottom to top, channels in B, G, R(, A) order
    for (y, source) in image.data().chunks_exact(width * 4).enumerate() {
        let row_start = pixel_offset + (height - 1 - y) * stride;
        // One pixel per column
        for (x, pixel) in source.chunks_exact(4).enumerate() {
            let dst = row_start + x * bytes_per_pixel;
            out[dst] = pixel[2];
            out[dst + 1] = pixel[1];
            out[dst + 2] = pixel[0];
            // The alpha byte exists only in 32-bit output
            if alpha {
                out[dst + 3] = pixel[3];
            }
        }
    }
    out
}
