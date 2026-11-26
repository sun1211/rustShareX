//! Palette pixels used by the GIF encoder, independent of any bitmap implementation.
//!
//! Original: `IndexedImage`. Ported from: `$TS packages/core/src/formats/image/gif/indexed-image.ts`.

use crate::error::CodecError;

/// A palette colour with alpha.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GifColor {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
    /// Alpha (below 128 counts as transparent).
    pub a: u8,
}

/// A picture of palette indices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexedImage {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
    palette: Vec<GifColor>,
}

impl IndexedImage {
    /// Original: the `IndexedImage` constructor: validates the size and the palette length.
    pub fn new(width: u32, height: u32, pixels: Vec<u8>, palette: Vec<GifColor>) -> Result<Self, CodecError> {
        // A GIF needs at least one pixel in each direction
        if width < 1 || height < 1 {
            return Err(CodecError::invalid("gif", "image dimensions must be at least 1"));
        }
        // The pixel count must match; a checked product keeps a huge size from wrapping
        let expected = (width as usize).checked_mul(height as usize);
        // A wrong pixel count (or a wrapped product) is refused
        if expected != Some(pixels.len()) {
            // Typed error
            return Err(CodecError::invalid("gif", "pixel count does not match the size"));
        }
        // The palette must hold 1..=256 entries
        if palette.is_empty() || palette.len() > 256 {
            return Err(CodecError::invalid("gif", "palette must hold 1 to 256 colours"));
        }
        Ok(Self {
            width,
            height,
            pixels,
            palette,
        })
    }

    /// Width in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Height in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// One palette index per pixel, row-major.
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// 1..=256 colours.
    pub fn palette(&self) -> &[GifColor] {
        &self.palette
    }

    /// Original: `ValidateGifSize`: the logical screen stores sizes in 16 bits.
    pub(crate) fn assert_gif_size(&self) -> Result<(), CodecError> {
        // Wider or taller than 65535 does not fit the descriptor
        if self.width > 0xffff || self.height > 0xffff {
            return Err(CodecError::out_of_range(
                "gif",
                "dimensions (65535 pixels at most)",
            ));
        }
        Ok(())
    }
}
