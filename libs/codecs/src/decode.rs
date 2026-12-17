//! Decoding of image files into straight RGBA, with the EXIF orientation applied.
//!
//! Original: `SkiaImageHelpers.Decode`. Ported from: `$TS packages/core/src/features/imaging/decode.ts`.

use std::io::Cursor;

use crate::error::CodecError;
use crate::gif::{decode_gif, gif_frames_to_rgba};
use crate::orientation::{apply_exif_orientation, read_exif_orientation};
use image::{ImageReader, Limits};
use sx_raster::{MAX_DIMENSION, MAX_PIXELS, RgbaImage};

/// Decodes PNG, JPEG, GIF (first frame), BMP, ICO, WebP or TIFF. Garbage and unknown formats are errors, never panics.
pub fn decode_image_raw(bytes: &[u8]) -> Result<RgbaImage, CodecError> {
    // GIF goes through the own decoder (animation-aware, bounded)
    if bytes.starts_with(b"GIF8") {
        let frames = gif_frames_to_rgba(&decode_gif(bytes)?)?;
        // The first composited frame is the picture; a GIF without frames has none
        return frames
            .into_iter()
            .next()
            .ok_or(CodecError::invalid("gif", "no frames"));
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DIMENSION);
    limits.max_image_height = Some(MAX_DIMENSION);
    // Cap the decoder's working memory: RGBA of the largest allowed picture
    limits.max_alloc = Some(MAX_PIXELS.saturating_mul(4));
    let mut reader = ImageReader::new(Cursor::new(bytes));
    reader.limits(limits);
    // Sniff the format from the signature
    let reader = reader
        .with_guessed_format()
        .map_err(|_| CodecError::Unrecognised)?;
    // No known signature
    if reader.format().is_none() {
        return Err(CodecError::Unrecognised);
    }
    let decoded = reader
        .decode()
        .map_err(|_| CodecError::invalid("image", "cannot decode"))?;
    let rgba = decoded.to_rgba8();
    Ok(RgbaImage::new(rgba.width(), rgba.height(), rgba.into_raw())?)
}

/// The width and height a picture's header states, without decoding it; `None` for unknown or broken data.
pub fn image_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?;
    reader.into_dimensions().ok()
}

/// Original: `decodeImage`: decode, then optionally rotate/mirror by the file's EXIF orientation.
pub fn decode_image(bytes: &[u8], apply_orientation: bool) -> Result<RgbaImage, CodecError> {
    let pixels = decode_image_raw(bytes)?;
    // Orientation is applied to the decoded pixels only on request
    if apply_orientation {
        return apply_exif_orientation(pixels, read_exif_orientation(bytes));
    }
    Ok(pixels)
}
