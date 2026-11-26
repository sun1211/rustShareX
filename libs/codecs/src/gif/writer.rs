//! GIF89a writer.
//!
//! Original: `IndexedImage.WriteHeader` / `WriteFrame` / `SaveGif` and `AnimatedGifCreator`. Ported from:
//! `$TS packages/core/src/formats/image/gif/writer.ts`.
// Sizes are validated to 16 bits and palettes to 256 entries before any arithmetic here, and the sub-block split uses `chunks`.
#![allow(clippy::arithmetic_side_effects)]

use super::indexed::IndexedImage;
use super::lzw::lzw_compress;
use crate::error::CodecError;

/// Original: `WriteHeader`: "GIF89a" and a logical screen descriptor without a global colour table.
pub fn gif_header(image: &IndexedImage) -> Result<Vec<u8>, CodecError> {
    // The descriptor stores 16-bit sizes
    image.assert_gif_size()?;
    let mut out = b"GIF89a".to_vec();
    out.extend_from_slice(&(image.width() as u16).to_le_bytes());
    out.extend_from_slice(&(image.height() as u16).to_le_bytes());
    // Packed byte 0x70: no global table, 8 bits of colour resolution; background index 0; aspect ratio 0
    out.extend_from_slice(&[0x70, 0, 0]);
    Ok(out)
}

/// Original: `CreateApplicationExtensionBlock`: NETSCAPE2.0 loop count (0 = endless).
pub fn gif_loop_block(repeat: u32) -> Vec<u8> {
    let mut out = vec![0x21, 0xff, 0x0b];
    out.extend_from_slice(b"NETSCAPE2.0");
    out.extend_from_slice(&[
        0x03,
        0x01,
        (repeat % 0x100) as u8,
        ((repeat / 0x100) % 0x100) as u8,
        0x00,
    ]);
    out
}

/// Original: `WriteFrame`: graphic control extension (disposal "restore background", transparency when the palette has an
/// entry with alpha below 128), image descriptor, local colour table, LZW data in 255-byte sub-blocks. `delay` is in
/// milliseconds and is stored in hundredths of a second.
pub fn gif_frame(image: &IndexedImage, delay: i64) -> Result<Vec<u8>, CodecError> {
    image.assert_gif_size()?;
    // 1. First palette entry that counts as transparent
    let transparent = image.palette().iter().position(|color| color.a < 128);
    // 2. Local colour table size: smallest power of two that holds the palette
    let mut bits = 1u32;
    // Grow until 2^bits covers every entry
    while (1usize << bits) < image.palette().len() {
        bits += 1;
    }
    let mut out = Vec::new();
    // 3. Graphic control extension: packed byte = disposal 2 (8) plus the transparency flag; delay in 1/100 s clamped to 16 bits
    let hundredths = (delay / 10).clamp(0, 0xffff) as u16;
    out.extend_from_slice(&[0x21, 0xf9, 4, 8 | u8::from(transparent.is_some())]);
    out.extend_from_slice(&hundredths.to_le_bytes());
    out.extend_from_slice(&[transparent.unwrap_or(0) as u8, 0]);
    // 4. Image descriptor: position 0,0, full size, local colour table flag + size
    out.extend_from_slice(&[0x2c, 0, 0, 0, 0]);
    out.extend_from_slice(&(image.width() as u16).to_le_bytes());
    out.extend_from_slice(&(image.height() as u16).to_le_bytes());
    out.push(0x80 | (bits - 1) as u8);
    // 5. The local colour table pads unused entries with black
    for i in 0..(1usize << bits) {
        // An entry past the palette is black
        match image.palette().get(i) {
            Some(color) => out.extend_from_slice(&[color.r, color.g, color.b]),
            None => out.extend_from_slice(&[0, 0, 0]),
        }
    }
    // 6. LZW data; the minimum code size is at least 2 (GIF spec)
    let minimum_code_size = bits.max(2);
    out.push(minimum_code_size as u8);
    let data = lzw_compress(image.pixels(), minimum_code_size);
    // Split into sub-blocks of at most 255 bytes, each prefixed with its length
    for block in data.chunks(255) {
        out.push(block.len() as u8);
        out.extend_from_slice(block);
    }
    // Block terminator
    out.push(0);
    Ok(out)
}

/// Original: `SaveGif`: one frame, delay 0, then the trailer.
pub fn save_gif(image: &IndexedImage) -> Result<Vec<u8>, CodecError> {
    let mut out = gif_header(image)?;
    out.extend(gif_frame(image, 0)?);
    out.push(0x3b);
    Ok(out)
}

/// How an animation is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnimatedGifOptions {
    /// Default delay between frames in milliseconds.
    pub delay: i64,
    /// Repeat count written into the loop extension (0 = forever).
    pub repeat: u32,
    /// Write the loop extension at all (Original: `Loop`, default true).
    pub loop_extension: bool,
}

impl Default for AnimatedGifOptions {
    fn default() -> Self {
        Self {
            delay: 100,
            repeat: 0,
            loop_extension: true,
        }
    }
}

/// Original: `AnimatedGifCreator`: the header comes from the first frame, every frame carries its own palette.
#[derive(Debug)]
pub struct AnimatedGifBuilder {
    options: AnimatedGifOptions,
    bytes: Vec<u8>,
    frames: usize,
}

impl AnimatedGifBuilder {
    /// An empty builder.
    pub fn new(options: AnimatedGifOptions) -> Self {
        Self {
            options,
            bytes: Vec::new(),
            frames: 0,
        }
    }

    /// Appends a frame; `delay` (milliseconds) defaults to the builder's. A failing frame leaves the builder unchanged.
    pub fn add_frame(&mut self, image: &IndexedImage, delay: Option<i64>) -> Result<(), CodecError> {
        let mut part = Vec::new();
        // The first frame writes the header (and the optional loop block) before itself
        if self.frames == 0 {
            part.extend(gif_header(image)?);
            // The loop block is optional
            if self.options.loop_extension {
                part.extend(gif_loop_block(self.options.repeat));
            }
        }
        part.extend(gif_frame(image, delay.unwrap_or(self.options.delay))?);
        self.bytes.extend(part);
        self.frames += 1;
        Ok(())
    }

    /// Frames added so far.
    pub fn frame_count(&self) -> usize {
        self.frames
    }

    /// The file, trailer included. Without frames there is nothing to terminate: an empty file, like the original.
    pub fn finish(mut self) -> Vec<u8> {
        // No frames: the original never opened the stream
        if self.frames == 0 {
            return Vec::new();
        }
        self.bytes.push(0x3b);
        self.bytes
    }
}
