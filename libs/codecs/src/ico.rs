//! ICO writer: sizes below 256 are bitmaps (XOR image plus AND mask), 256 is a PNG, as Windows expects.
//!
//! Original: `IconConverterService` and `SkiaImageHelpers.GetIconBytes`. Ported from: `$TS packages/core/src/formats/image/ico.ts`.
// Pixel and palette math is on 8-bit samples; offsets derive from icon sizes of at most 256 and from entry lengths that
// the caller built, so plain arithmetic cannot overflow here.
#![allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]

use crate::error::CodecError;
use crate::png::{PNG_SIGNATURE, PngBitDepth, PngOptions, encode_png, png_chunk};
use miniz_oxide::deflate::compress_to_vec_zlib;
use sx_raster::RgbaImage;

/// Original `IconBitDepth`: 8 = indexed palette, 32 = true colour with alpha.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconBitDepth {
    /// Indexed palette.
    Indexed8,
    /// True colour with alpha.
    Bit32,
}

impl IconBitDepth {
    /// Bits per pixel as written in the file.
    fn bits(self) -> u16 {
        // The two depths the format writer knows
        match self {
            Self::Indexed8 => 8,
            Self::Bit32 => 32,
        }
    }
}

/// Original `IconConverterService.SupportedSizes`.
pub const ICON_SIZES: [u32; 6] = [16, 32, 48, 64, 128, 256];

/// One encoded icon image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconEntry {
    /// Square edge in pixels.
    pub size: u32,
    /// Pixel format.
    pub bit_depth: IconBitDepth,
    /// Bitmap (below 256) or PNG (256) bytes.
    pub data: Vec<u8>,
}

/// A palette colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IconColor {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
}

impl IconColor {
    /// `(r, g, b)`.
    pub fn as_tuple(self) -> (u8, u8, u8) {
        (self.r, self.g, self.b)
    }
}

/// Original: `GetPaletteIndex`: index 0 is transparent, 1..=252 a 6x7x6 colour cube, 253..=255 extra grays.
pub fn icon_palette_index(r: u8, g: u8, b: u8, a: u8) -> u8 {
    // Alpha below 128 maps to the transparent entry
    if a < 128 {
        return 0;
    }
    let red = (u32::from(r) * 5 + 127) / 255;
    let green = (u32::from(g) * 6 + 127) / 255;
    let blue = (u32::from(b) * 5 + 127) / 255;
    (1 + red * 42 + green * 6 + blue) as u8
}

/// Original: `GetPaletteColor`.
pub fn icon_palette_color(index: u8) -> IconColor {
    // Entry 0 is transparent (its colour is written as black)
    if index == 0 {
        return IconColor { r: 0, g: 0, b: 0 };
    }
    // Entries above 252 are grays
    if index > 252 {
        let gray = ((u32::from(index) - 252) * 255 / 3) as u8;
        return IconColor {
            r: gray,
            g: gray,
            b: gray,
        };
    }
    let value = u32::from(index) - 1;
    IconColor {
        r: (value / 42 * 255 / 5) as u8,
        g: (value / 6 % 7 * 255 / 6) as u8,
        b: (value % 6 * 255 / 5) as u8,
    }
}

/// Rounds up to a multiple of four.
fn align_to_four(value: usize) -> usize {
    (value + 3) & !3
}

/// Original: `EncodeBitmap`: BITMAPINFOHEADER with double height, bottom-up pixels, then the 1-bit AND mask.
pub fn encode_icon_bitmap(image: &RgbaImage, bit_depth: IconBitDepth) -> Result<Vec<u8>, CodecError> {
    // An icon edge is at most 256 pixels
    if image.width() > 256 || image.height() > 256 {
        return Err(CodecError::out_of_range("ico", "icon size"));
    }
    let indexed = bit_depth == IconBitDepth::Indexed8;
    let width = image.width() as usize;
    let height = image.height() as usize;
    // Indexed rows are 1 byte per pixel, 32-bit rows 4 bytes
    let xor_stride = if indexed { align_to_four(width) } else { width * 4 };
    let mask_stride = align_to_four(width.div_ceil(8));
    // Only the indexed form carries a 256-entry palette
    let palette_size = if indexed { 256 * 4 } else { 0 };
    let image_size = xor_stride * height + mask_stride * height;
    let mut out = vec![0u8; 40 + palette_size + image_size];
    // 1. BITMAPINFOHEADER: size, width, height x2 (XOR + AND), planes, bits, BI_RGB, image size, colours used
    out[0..4].copy_from_slice(&40u32.to_le_bytes());
    out[4..8].copy_from_slice(&image.width().to_le_bytes());
    out[8..12].copy_from_slice(&(image.height() * 2).to_le_bytes());
    out[12..14].copy_from_slice(&1u16.to_le_bytes());
    out[14..16].copy_from_slice(&bit_depth.bits().to_le_bytes());
    out[20..24].copy_from_slice(&(image_size as u32).to_le_bytes());
    // Colours used: 256 for the indexed form, 0 (all) otherwise
    out[32..36].copy_from_slice(&(if indexed { 256u32 } else { 0 }).to_le_bytes());
    // 2. Palette (B, G, R, 0) for the indexed form
    if indexed {
        // Write all 256 entries
        for i in 0..=255u8 {
            let c = icon_palette_color(i);
            let at = 40 + usize::from(i) * 4;
            out[at] = c.b;
            out[at + 1] = c.g;
            out[at + 2] = c.r;
        }
    }
    // 3. XOR image, bottom row first
    let xor_start = 40 + palette_size;
    let mask_start = xor_start + xor_stride * height;
    // Rows are visited top to bottom but stored bottom to top
    for (y, source) in image.data().chunks_exact(width * 4).enumerate() {
        let row = xor_start + (height - 1 - y) * xor_stride;
        let mask_row = mask_start + (height - 1 - y) * mask_stride;
        // One pixel per column
        for (x, p) in source.chunks_exact(4).enumerate() {
            // Indexed: one palette index byte; true colour: B, G, R, A
            if indexed {
                out[row + x] = icon_palette_index(p[0], p[1], p[2], p[3]);
            } else {
                out[row + x * 4..row + x * 4 + 4].copy_from_slice(&[p[2], p[1], p[0], p[3]]);
            }
            // 4. AND mask: a set bit marks a transparent pixel (alpha below 128), MSB first
            if p[3] < 128 {
                out[mask_row + (x >> 3)] |= 0x80 >> (x & 7);
            }
        }
    }
    Ok(out)
}

/// Original: `EncodeIndexedPng`: 8-bit palette PNG (palette index 0 transparent through tRNS), no row filter.
pub fn encode_indexed_png(image: &RgbaImage) -> Result<Vec<u8>, CodecError> {
    let width = image.width() as usize;
    let mut header = Vec::with_capacity(13);
    header.extend_from_slice(&image.width().to_be_bytes());
    header.extend_from_slice(&image.height().to_be_bytes());
    // Bit depth 8, colour type 3 (indexed), deflate, adaptive filtering, no interlace
    header.extend_from_slice(&[8, 3, 0, 0, 0]);
    let mut palette = Vec::with_capacity(256 * 3);
    // The 256-entry palette
    for i in 0..=255u8 {
        let c = icon_palette_color(i);
        palette.extend_from_slice(&[c.r, c.g, c.b]);
    }
    // Opaque everywhere except entry 0
    let mut alpha = vec![255u8; 256];
    alpha[0] = 0;
    // Each scanline is a filter byte (0 = none) followed by one palette index per pixel
    let mut raw = Vec::with_capacity((width + 1) * image.height() as usize);
    // Rows top to bottom
    for source in image.data().chunks_exact(width * 4) {
        raw.push(0);
        raw.extend(
            source
                .chunks_exact(4)
                .map(|p| icon_palette_index(p[0], p[1], p[2], p[3])),
        );
    }
    let mut out = PNG_SIGNATURE.to_vec();
    out.extend(png_chunk("IHDR", &header));
    out.extend(png_chunk("PLTE", &palette));
    out.extend(png_chunk("tRNS", &alpha));
    out.extend(png_chunk("IDAT", &compress_to_vec_zlib(&raw, 6)));
    out.extend(png_chunk("IEND", &[]));
    Ok(out)
}

/// One icon image of a square size: 256 is a PNG (indexed or RGBA), smaller sizes are bitmaps.
pub fn encode_icon_entry(image: &RgbaImage, bit_depth: IconBitDepth) -> Result<IconEntry, CodecError> {
    // 256x256 entries are PNG-compressed
    if image.width() == 256 {
        // Each depth has its own PNG flavour
        let data = match bit_depth {
            IconBitDepth::Indexed8 => encode_indexed_png(image)?,
            IconBitDepth::Bit32 => {
                let options = PngOptions {
                    bit_depth: PngBitDepth::Bit32,
                    compression_level: 6,
                    ..PngOptions::default()
                };
                // No size limit is set, so the bytes are always present
                encode_png(image, &options)?.bytes.unwrap_or_default()
            }
        };
        // The 256 entry is complete
        return Ok(IconEntry {
            size: 256,
            bit_depth,
            data,
        });
    }
    Ok(IconEntry {
        size: image.width(),
        bit_depth,
        data: encode_icon_bitmap(image, bit_depth)?,
    })
}

/// Original: `WriteIcon`: ICONDIR followed by the entries and then their data.
pub fn write_icon(entries: &[IconEntry]) -> Result<Vec<u8>, CodecError> {
    // The directory count is a 16-bit field
    let count = u16::try_from(entries.len()).map_err(|_| CodecError::out_of_range("ico", "entry count"))?;
    let header_size = 6 + entries.len() * 16;
    let mut out = vec![0u8; header_size];
    out[2..4].copy_from_slice(&1u16.to_le_bytes());
    out[4..6].copy_from_slice(&count.to_le_bytes());
    // One 16-byte directory entry per image, then the image data itself
    for (index, entry) in entries.iter().enumerate() {
        let at = 6 + index * 16;
        // 256 is stored as 0 in the one-byte width and height fields
        let edge = if entry.size >= 256 { 0 } else { entry.size as u8 };
        let offset = u32::try_from(out.len()).map_err(|_| CodecError::out_of_range("ico", "file size"))?;
        let length =
            u32::try_from(entry.data.len()).map_err(|_| CodecError::out_of_range("ico", "entry size"))?;
        out[at] = edge;
        out[at + 1] = edge;
        out[at + 4..at + 6].copy_from_slice(&1u16.to_le_bytes());
        out[at + 6..at + 8].copy_from_slice(&entry.bit_depth.bits().to_le_bytes());
        out[at + 8..at + 12].copy_from_slice(&length.to_le_bytes());
        out[at + 12..at + 16].copy_from_slice(&offset.to_le_bytes());
        out.extend_from_slice(&entry.data);
    }
    Ok(out)
}

/// Original: `SkiaImageHelpers.GetIconBytes`: a single 32-bit icon wrapping the PNG as is (0 means 256 or more).
pub fn wrap_png_as_icon(png: &[u8], width: u32, height: u32) -> Vec<u8> {
    // ICONDIR (one image) + ICONDIRENTRY, then the PNG bytes at offset 22
    let mut out = vec![0u8; 22];
    // ICONDIR: reserved 0, type 1 (icon), one image
    out[2..4].copy_from_slice(&1u16.to_le_bytes());
    out[4..6].copy_from_slice(&1u16.to_le_bytes());
    // Entry width and height: 0 stands for 256 or more
    out[6] = if width < 256 { width as u8 } else { 0 }; // 0 means 256 or more
    out[7] = if height < 256 { height as u8 } else { 0 }; // 0 means 256 or more
    // Planes 1, 32 bits per pixel, data length, data offset
    out[10..12].copy_from_slice(&1u16.to_le_bytes());
    out[12..14].copy_from_slice(&32u16.to_le_bytes());
    out[14..18].copy_from_slice(&(png.len() as u32).to_le_bytes());
    out[18..22].copy_from_slice(&22u32.to_le_bytes());
    out.extend_from_slice(png);
    out
}
