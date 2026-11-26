//! PNG writer and chunk stripper.
//!
//! Original: `SkiaImageHelpers.SavePNG` / `PNGStripChunks`. Ported from: `$TS packages/core/src/formats/image/png.ts`.
// Pixel and filter math runs on 8-bit samples inside buffers whose size `RgbaImage` already validated, so plain arithmetic
// and indexing cannot overflow or leave the buffer; offsets read from a file (`strip_png_chunks`) use checked operations.
#![allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]

use crate::error::CodecError;
use miniz_oxide::deflate::compress_to_vec_zlib;
use sx_raster::RgbaImage;

/// Original `SKPngEncoderFilterFlags`: one filter for every row, or the encoder picks per row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PngFilter {
    /// Filter type 0.
    None,
    /// Filter type 1.
    Sub,
    /// Filter type 2.
    Up,
    /// Filter type 3.
    Avg,
    /// Filter type 4.
    Paeth,
    /// Cheapest of the five per row.
    All,
}

/// Original `PNGBitDepth`: `Default` and `Bit32` write RGBA, `Bit24` RGB, `Automatic` RGB when nothing is transparent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PngBitDepth {
    /// RGBA.
    #[default]
    Default,
    /// RGB when every pixel is opaque, RGBA otherwise.
    Automatic,
    /// RGBA.
    Bit32,
    /// RGB, alpha dropped.
    Bit24,
}

/// How to write a PNG.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PngOptions {
    /// Output channels.
    pub bit_depth: PngBitDepth,
    /// Row filter.
    pub filter: PngFilter,
    /// zlib level, clamped to 0..=9 (0 = stored); the encoder default is 6, the ShareX setting default 1.
    pub compression_level: i32,
    /// Report `limit_exceeded` instead of bytes when the file would be larger than this many bytes.
    pub size_limit: Option<usize>,
}

impl Default for PngOptions {
    fn default() -> Self {
        Self {
            bit_depth: PngBitDepth::Default,
            filter: PngFilter::All,
            compression_level: 6,
            size_limit: None,
        }
    }
}

/// Outcome of [`encode_png`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PngResult {
    /// The file; `None` when the size limit was exceeded.
    pub bytes: Option<Vec<u8>>,
    /// True when the output outgrew `size_limit`.
    pub limit_exceeded: bool,
}

/// The eight signature bytes every PNG starts with.
pub(crate) const PNG_SIGNATURE: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];

/// Bytes a PNG adds around its zlib stream: signature, IHDR chunk, IDAT framing, IEND chunk.
const PNG_OVERHEAD_BYTES: usize = 8 + 25 + 12 + 12;

/// CRC-32 (IEEE, reflected) lookup table, built at compile time.
const CRC_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut n = 0;
    // One entry per byte value
    while n < 256 {
        let mut c = n as u32;
        let mut k = 0;
        // Eight shift steps with the reflected polynomial
        while k < 8 {
            c = if c & 1 != 0 {
                0xedb8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
            k += 1;
        }
        table[n] = c;
        n += 1;
    }
    table
};

/// CRC-32 over the concatenation of `parts`.
fn crc32(parts: &[&[u8]]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    // Feed every byte of every part through the table
    for part in parts {
        for &byte in *part {
            crc = CRC_TABLE[((crc ^ u32::from(byte)) & 0xff) as usize] ^ (crc >> 8);
        }
    }
    !crc
}

/// One chunk: length, type, data, CRC over type and data.
pub fn png_chunk(kind: &str, data: &[u8]) -> Vec<u8> {
    let kind_bytes = kind.as_bytes();
    let mut out = Vec::with_capacity(12 + data.len());
    // Layout: length, type, data, CRC
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind_bytes);
    out.extend_from_slice(data);
    out.extend_from_slice(&crc32(&[kind_bytes, data]).to_be_bytes());
    out
}

/// True when any pixel has alpha below 255 (Original: `IsImageTransparent`).
pub(crate) fn has_transparency(image: &RgbaImage) -> bool {
    // Alpha is every fourth byte
    image.data().chunks_exact(4).any(|pixel| pixel[3] < 255)
}

/// Filters one row with PNG filter `kind` into `out[1..]`, writes the type byte at `out[0]` and returns the row cost: the sum of
/// the filtered bytes read as signed numbers (bytes near 0 or 255 compress best).
fn filter_row(kind: u8, row: &[u8], previous: &[u8], bpp: usize, out: &mut [u8]) -> u64 {
    out[0] = kind;
    let mut cost = 0u64;
    // Every byte is predicted from its left (a), above (b) and upper-left (c) neighbours; the left ones are 0 for the first pixel
    for i in 0..row.len() {
        // The left neighbours do not exist for the first pixel
        let a = if i >= bpp { i32::from(row[i - bpp]) } else { 0 };
        let b = i32::from(previous[i]);
        // Same for the upper-left one
        let c = if i >= bpp { i32::from(previous[i - bpp]) } else { 0 };
        // The predictor of each filter type
        let predictor = match kind {
            1 => a,
            2 => b,
            3 => (a + b) >> 1,
            4 => {
                let (pa, pb, pc) = ((b - c).abs(), (a - c).abs(), (a + b - c - c).abs());
                // Left is closest (ties prefer left, then above)
                if pa <= pb && pa <= pc {
                    a
                } else if pb <= pc {
                    b
                } else {
                    c
                }
            }
            _ => 0,
        };
        let value = ((i32::from(row[i]) - predictor) & 255) as u8;
        out[i + 1] = value;
        // |signed byte|
        cost += u64::from(if value < 128 { value } else { 255 - value + 1 });
    }
    cost
}

/// Output channels: RGB (3) for 24-bit, or for `Automatic` when every pixel is opaque; RGBA (4) otherwise.
fn channels_for(image: &RgbaImage, depth: PngBitDepth) -> usize {
    // Alpha is kept unless the depth says to drop it
    match depth {
        PngBitDepth::Bit24 => 3,
        PngBitDepth::Automatic if !has_transparency(image) => 3,
        PngBitDepth::Automatic | PngBitDepth::Default | PngBitDepth::Bit32 => 4,
    }
}

/// Filtered image data: one filter type byte then the filtered row, for every row.
fn filter_image(image: &RgbaImage, channels: usize, filter: PngFilter) -> Result<Vec<u8>, CodecError> {
    let width = image.width() as usize;
    let row_bytes = width * channels;
    let total = (row_bytes + 1)
        .checked_mul(image.height() as usize)
        .ok_or_else(|| CodecError::out_of_range("png", "image size"))?;
    let mut filtered = vec![0u8; total];
    // The row above the first image row is all zeros (PNG spec 9.2)
    let mut previous = vec![0u8; row_bytes];
    let mut row = vec![0u8; row_bytes];
    let mut candidate = vec![0u8; row_bytes + 1];
    let mut best_buffer = vec![0u8; row_bytes + 1];
    // One filtered row per image row
    for (y, source) in image.data().chunks_exact(width * 4).enumerate() {
        // 1. The row's bytes: RGBA as is, RGB with the alpha dropped (not composited)
        if channels == 4 {
            row.copy_from_slice(source);
        } else {
            // Copy R, G, B of each pixel
            for (dst, src) in row.chunks_exact_mut(3).zip(source.chunks_exact(4)) {
                dst.copy_from_slice(&src[..3]);
            }
        }
        // 2. One fixed filter, or the cheapest of all five (ties keep the lower type)
        let fixed = match filter {
            PngFilter::None => Some(0),
            PngFilter::Sub => Some(1),
            PngFilter::Up => Some(2),
            PngFilter::Avg => Some(3),
            PngFilter::Paeth => Some(4),
            PngFilter::All => None,
        };
        // A fixed filter writes straight into the output
        if let Some(kind) = fixed {
            filter_row(kind, &row, &previous, channels, &mut best_buffer);
        } else {
            let mut best_cost = u64::MAX;
            // Try every type and keep the cheapest
            for kind in 0..5u8 {
                let cost = filter_row(kind, &row, &previous, channels, &mut candidate);
                // Strictly cheaper only, so ties keep the lower type
                if cost < best_cost {
                    best_cost = cost;
                    best_buffer.copy_from_slice(&candidate);
                }
            }
        }
        filtered[y * (row_bytes + 1)..(y + 1) * (row_bytes + 1)].copy_from_slice(&best_buffer);
        std::mem::swap(&mut previous, &mut row);
    }
    Ok(filtered)
}

/// Signature, IHDR (8-bit RGB or RGBA), one IDAT holding the zlib stream, IEND.
fn png_from_zlib(width: u32, height: u32, channels: usize, zlib: &[u8]) -> Vec<u8> {
    let mut header = Vec::with_capacity(13);
    header.extend_from_slice(&width.to_be_bytes());
    header.extend_from_slice(&height.to_be_bytes());
    // Bit depth 8; colour type 6 = RGBA, 2 = RGB; deflate, adaptive filtering, no interlace
    header.extend_from_slice(&[8, if channels == 4 { 6 } else { 2 }, 0, 0, 0]);
    let mut out = PNG_SIGNATURE.to_vec();
    out.extend(png_chunk("IHDR", &header));
    out.extend(png_chunk("IDAT", zlib));
    out.extend(png_chunk("IEND", &[]));
    out
}

/// Encodes straight-alpha RGBA as a PNG. Returns `limit_exceeded` instead of bytes when the output outgrows `size_limit`.
pub fn encode_png(image: &RgbaImage, options: &PngOptions) -> Result<PngResult, CodecError> {
    // 1. RGB output for 24-bit, or for Automatic when every pixel is opaque; everything else keeps alpha
    let channels = channels_for(image, options.bit_depth);
    let level = options.compression_level.clamp(0, 9) as u8;
    let limit = options.size_limit.unwrap_or(usize::MAX);
    // 2. Filter every row, then compress once at the end
    let filtered = filter_image(image, channels, options.filter)?;
    let compressed = compress_to_vec_zlib(&filtered, level);
    // 3. Too big already without assembling: report it instead of the bytes
    if PNG_OVERHEAD_BYTES.saturating_add(compressed.len()) > limit {
        return Ok(PngResult {
            bytes: None,
            limit_exceeded: true,
        });
    }
    // 4. Assemble signature, IHDR, IDAT, IEND
    let bytes = png_from_zlib(image.width(), image.height(), channels, &compressed);
    // The assembled file is the final judge of the limit
    if bytes.len() > limit {
        return Ok(PngResult {
            bytes: None,
            limit_exceeded: true,
        });
    }
    Ok(PngResult {
        bytes: Some(bytes),
        limit_exceeded: false,
    })
}

/// Original: `PNGStripChunks`: copies the PNG without the listed chunk types. Stops at the first truncated chunk.
pub fn strip_png_chunks(png: &[u8], chunk_types: &[&str]) -> Vec<u8> {
    // The signature always stays
    let mut out: Vec<u8> = png.get(..8).unwrap_or(png).to_vec();
    let mut pos = 8usize;
    // Each chunk is length(4) type(4) data(length) crc(4)
    while let Some(header) = png.get(pos..pos.saturating_add(8)) {
        let length = u32::from_be_bytes([header[0], header[1], header[2], header[3]]) as usize;
        let kind = String::from_utf8_lossy(&header[4..8]).into_owned();
        let end = pos.saturating_add(8).saturating_add(length).saturating_add(4);
        let listed = chunk_types.contains(&kind.as_str());
        // A chunk running past the end is cut off: keep what is there unless it is listed
        if end > png.len() {
            if !listed {
                out.extend_from_slice(png.get(pos..).unwrap_or_default());
            }
            break;
        }
        // Chunks not on the strip list are kept
        if !listed {
            out.extend_from_slice(png.get(pos..end).unwrap_or_default());
        }
        pos = end;
    }
    out
}

/// Original: `PNGStripColorSpaceInformation`: gAMA, cHRM, sRGB and iCCP (PNG spec 4.2.2.1 to 4.2.2.4).
pub fn strip_png_color_space(png: &[u8]) -> Vec<u8> {
    strip_png_chunks(png, &["gAMA", "cHRM", "sRGB", "iCCP"])
}
