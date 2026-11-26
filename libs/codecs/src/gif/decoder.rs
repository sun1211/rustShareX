//! Minimal GIF decoder (frames, delays, palette indices) for the GIF trimmer and the image viewer. Handles GIF87a/89a, global
//! and local colour tables, graphic control extensions (delay, transparency, disposal), interlacing, and skips every other
//! extension. Frames are composited onto a canvas with the disposal methods.
//!
//! Original: `ShareX.ImageEffectsLib` GIF handling through `System.Drawing`/Skia. Ported from:
//! `$TS packages/core/src/formats/image/gif/decoder.ts`.
// Every position is at most `data.len()` plus a few bytes and every size is a 16-bit value or a product of two of them, so
// plain arithmetic cannot overflow a 64-bit `usize`; all reads of the input go through `.get()`.
#![allow(clippy::arithmetic_side_effects)]

use super::indexed::GifColor;
use super::lzw::lzw_decompress;
use crate::error::CodecError;
use sx_raster::{MAX_PIXELS, RasterError, RgbaImage};

/// Cap on the pixels a whole GIF may decode to (all frames together), so a tiny file cannot ask for gigabytes.
const MAX_TOTAL_PIXELS: usize = 1 << 29;

/// One frame of a GIF.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GifFrame {
    /// Frame rectangle on the logical screen: left.
    pub left: u32,
    /// Frame rectangle on the logical screen: top.
    pub top: u32,
    /// Frame width.
    pub width: u32,
    /// Frame height.
    pub height: u32,
    /// Palette indices of the frame rectangle, row-major (deinterlaced).
    pub indices: Vec<u8>,
    /// The frame's colour table (local, else global).
    pub palette: Vec<GifColor>,
    /// Delay in milliseconds (hundredths of a second times 10).
    pub delay_ms: u32,
    /// The index that is see-through, when the control extension flags one.
    pub transparent_index: Option<u8>,
    /// 0 or 1 = leave, 2 = restore to background, 3 = restore to previous.
    pub disposal: u8,
}

/// A decoded GIF file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedGif {
    /// Logical screen width.
    pub width: u32,
    /// Logical screen height.
    pub height: u32,
    /// Loop count from NETSCAPE2.0 (0 = forever), `None` when the extension is absent.
    pub loop_count: Option<u32>,
    /// Frames in file order.
    pub frames: Vec<GifFrame>,
}

/// A byte, 0 when it is past the end (the `$TS` reader's `?? 0`).
fn byte(data: &[u8], at: usize) -> u8 {
    data.get(at).copied().unwrap_or(0)
}

/// A little-endian 16-bit number.
fn word(data: &[u8], at: usize) -> u32 {
    u32::from(byte(data, at)) | (u32::from(byte(data, at + 1)) << 8)
}

/// `size` colour table entries starting at `at` (missing bytes read as 0).
fn read_palette(data: &[u8], at: usize, size: usize) -> Vec<GifColor> {
    (0..size)
        .map(|i| GifColor {
            r: byte(data, at + i * 3),
            g: byte(data, at + i * 3 + 1),
            b: byte(data, at + i * 3 + 2),
            a: 255,
        })
        .collect()
}

/// Reads a sequence of data sub-blocks starting at `at`; returns the joined payload and the position after the terminator.
fn read_sub_blocks(data: &[u8], at: usize) -> (Vec<u8>, usize) {
    let mut bytes = Vec::new();
    let mut pos = at;
    // Each sub-block is a length byte and that many bytes; length 0 (or the end of the data) ends the sequence
    while pos < data.len() && byte(data, pos) != 0 {
        let length = usize::from(byte(data, pos));
        let start = pos + 1;
        // Copy the sub-block payload (a short last block keeps what is there)
        if let Some(payload) = data.get(start..(start + length).min(data.len())) {
            bytes.extend_from_slice(payload);
        }
        pos += 1 + length;
    }
    (bytes, pos + 1)
}

/// Rows of an interlaced image are stored in four passes: every 8th from 0, every 8th from 4, every 4th from 2, every 2nd from 1.
fn deinterlace(indices: &[u8], width: usize, height: usize) -> Vec<u8> {
    let mut out = vec![0u8; indices.len()];
    let mut source = 0usize;
    // Place each stored row at its real position
    for (start, step) in [(0usize, 8usize), (4, 8), (2, 4), (1, 2)] {
        // Rows of this pass
        for row in (start..height).step_by(step) {
            // Copy the stored row to its display position
            if let (Some(from), Some(to)) = (
                indices.get(source * width..(source + 1) * width),
                out.get_mut(row * width..(row + 1) * width),
            ) {
                to.copy_from_slice(from);
            }
            source += 1;
        }
    }
    out
}

/// Decodes the frames of a GIF87a/89a file.
pub fn decode_gif(data: &[u8]) -> Result<DecodedGif, CodecError> {
    // 1. Signature and logical screen descriptor: only GIF87a and GIF89a are valid
    let signature = data.get(..6);
    // Anything but the two GIF versions is not a GIF
    if signature != Some(b"GIF87a".as_slice()) && signature != Some(b"GIF89a".as_slice()) {
        // Refuse with a typed error
        return Err(CodecError::invalid("gif", "not a GIF file"));
    }
    // A file that ends inside the logical screen descriptor is truncated (stricter than $TS, which reads zeros)
    if data.len() < 13 {
        return Err(CodecError::invalid("gif", "truncated header"));
    }
    let width = word(data, 6);
    let height = word(data, 8);
    let packed = byte(data, 10);
    let mut pos = 13usize;
    // 2. Optional global colour table: the packed byte says whether it follows and how big it is (2 << n entries)
    let mut global_palette = Vec::new();
    // The flag bit says a global colour table follows
    if packed & 0x80 != 0 {
        let size = 2usize << (packed & 7);
        global_palette = read_palette(data, pos, size);
        pos += size * 3;
    }
    let mut frames: Vec<GifFrame> = Vec::new();
    let mut loop_count = None;
    let mut total_pixels = 0usize;
    // State carried from a graphic control extension to the next image
    let (mut delay_ms, mut transparent_index, mut disposal) = (0u32, None, 0u8);
    // 3. Blocks until the trailer
    while pos < data.len() {
        let marker = byte(data, pos);
        pos += 1;
        // Trailer
        if marker == 0x3b {
            break;
        }
        // Extension: label, then sub-blocks
        if marker == 0x21 {
            let label = byte(data, pos);
            pos += 1;
            // Graphic control extension: packed flags, delay, transparent index
            if label == 0xf9 {
                let flags = byte(data, pos + 1);
                delay_ms = word(data, pos + 2) * 10;
                disposal = (flags >> 2) & 7;
                // The transparency flag (bit 0) makes the index meaningful
                transparent_index = if flags & 1 != 0 {
                    data.get(pos + 4).copied()
                } else {
                    None
                };
                pos = read_sub_blocks(data, pos).1;
                continue;
            }
            let (_, next) = read_sub_blocks(data, pos);
            // Application extension NETSCAPE2.0 sub-block 1: the loop count
            if label == 0xff && data.get(pos + 1..pos + 12) == Some(b"NETSCAPE2.0".as_slice()) {
                let (loop_bytes, _) = read_sub_blocks(data, pos + 1 + 11);
                // Sub-block id 1 followed by the 16-bit count
                if loop_bytes.first() == Some(&1) {
                    loop_count = Some(
                        u32::from(loop_bytes.get(1).copied().unwrap_or(0))
                            | (u32::from(loop_bytes.get(2).copied().unwrap_or(0)) << 8),
                    );
                }
            }
            pos = next;
            continue;
        }
        // Anything else must be an image descriptor
        if marker != 0x2c {
            return Err(CodecError::invalid("gif", "unexpected block in GIF data"));
        }
        let (left, top) = (word(data, pos), word(data, pos + 2));
        let (frame_width, frame_height) = (word(data, pos + 4), word(data, pos + 6));
        let flags = byte(data, pos + 8);
        pos += 9;
        // Optional local colour table replaces the global one for this frame
        let mut palette = global_palette.clone();
        // The flag bit says a local colour table follows
        if flags & 0x80 != 0 {
            let size = 2usize << (flags & 7);
            palette = read_palette(data, pos, size);
            pos += size * 3;
        }
        let minimum_code_size = data.get(pos).copied().unwrap_or(2);
        pos += 1;
        let (compressed, next) = read_sub_blocks(data, pos);
        pos = next;
        // A frame bigger than the engine's picture limit, or a file that decodes to too many pixels, is refused up front
        let area = frame_width as usize * frame_height as usize;
        total_pixels += area;
        // Over a limit: refuse
        if area > MAX_PIXELS as usize || total_pixels > MAX_TOTAL_PIXELS {
            // Typed error, nothing allocated
            return Err(CodecError::out_of_range("gif", "decoded size"));
        }
        // The minimum code size is 2..=8 in a valid file; larger values would overflow the 12-bit dictionary
        // Outside the supported range: refuse
        if !(1..=11).contains(&minimum_code_size) {
            // Typed error
            return Err(CodecError::invalid("gif", "bad LZW minimum code size"));
        }
        let raw = lzw_decompress(&compressed, u32::from(minimum_code_size), area);
        // Interlaced frames store their rows in four passes
        let indices = if flags & 0x40 != 0 {
            deinterlace(&raw, frame_width as usize, frame_height as usize)
        } else {
            raw
        };
        frames.push(GifFrame {
            left,
            top,
            width: frame_width,
            height: frame_height,
            indices,
            palette,
            delay_ms,
            transparent_index,
            disposal,
        });
        // The control extension applies to one image only
        (delay_ms, transparent_index, disposal) = (0, None, 0);
    }
    Ok(DecodedGif {
        width,
        height,
        loop_count,
        frames,
    })
}

/// Composites the frames onto the logical screen with their disposal methods; one full-size RGBA image per frame.
pub fn gif_frames_to_rgba(gif: &DecodedGif) -> Result<Vec<RgbaImage>, CodecError> {
    let (width, height) = (gif.width as usize, gif.height as usize);
    // A screen with no pixels or beyond the engine limit cannot hold a picture: refuse it before allocating
    // A screen with no pixels cannot hold a picture
    if width == 0 || height == 0 {
        // Typed raster error
        return Err(RasterError::ZeroSize {
            width: gif.width,
            height: gif.height,
        }
        .into());
    }
    // A screen beyond the engine limit is refused before allocating its canvas
    if width * height > MAX_PIXELS as usize {
        // Typed raster error
        return Err(RasterError::TooLarge {
            width: gif.width,
            height: gif.height,
        }
        .into());
    }
    let mut canvas = vec![0u8; width * height * 4];
    let mut images = Vec::with_capacity(gif.frames.len());
    // Draw each frame, snapshot the canvas, then apply the frame's disposal
    for frame in &gif.frames {
        // Disposal 3 needs the canvas as it was before this frame
        let before = if frame.disposal == 3 {
            Some(canvas.clone())
        } else {
            None
        };
        // Paint the non-transparent pixels of the frame rectangle
        for y in 0..frame.height as usize {
            for x in 0..frame.width as usize {
                let index = frame
                    .indices
                    .get(y * frame.width as usize + x)
                    .copied()
                    .unwrap_or(0);
                let (cx, cy) = (frame.left as usize + x, frame.top as usize + y);
                // Outside the screen or the transparent colour: leave the canvas alone
                if cx >= width || cy >= height || frame.transparent_index == Some(index) {
                    continue;
                }
                let color = frame
                    .palette
                    .get(usize::from(index))
                    .copied()
                    .unwrap_or(GifColor {
                        r: 0,
                        g: 0,
                        b: 0,
                        a: 255,
                    });
                let at = (cy * width + cx) * 4;
                // Pixels outside the screen are skipped by the bounds-checked slice
                if let Some(pixel) = canvas.get_mut(at..at + 4) {
                    pixel.copy_from_slice(&[color.r, color.g, color.b, 255]);
                }
            }
        }
        images.push(RgbaImage::new(gif.width, gif.height, canvas.clone())?);
        // Disposal 2 clears the frame rectangle to transparent; 3 restores the previous canvas
        if frame.disposal == 2 {
            // Clear pixel by pixel, staying inside the screen
            for y in 0..frame.height as usize {
                for x in 0..frame.width as usize {
                    let (cx, cy) = (frame.left as usize + x, frame.top as usize + y);
                    let at = (cy * width + cx) * 4;
                    // Only cells inside the screen are cleared
                    if let (true, true, Some(pixel)) = (cx < width, cy < height, canvas.get_mut(at..at + 4)) {
                        pixel.fill(0);
                    }
                }
            }
        } else if let Some(saved) = before {
            canvas = saved;
        }
    }
    Ok(images)
}
