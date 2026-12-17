//! Image file codecs: PNG, JPEG, BMP and ICO writers, a GIF reader/writer with its quantisers, decoding of the common
//! formats, EXIF orientation and the `PrepareImage` encode decision.
//!
//! Original: `SkiaImageHelpers` / `ImageHelpers` / `TaskHelpers.PrepareImage` (ShareX.HelpersLib, ShareX).
//! Ported from: `$TS packages/core/src/formats/image/**` and `packages/core/src/features/imaging/{prepare-image,decode,background}.ts`.
//!
//! WebP, TIFF and ICO are decode-only (the original has no encoder for them either).
#![forbid(unsafe_code)]
#![deny(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
// Pixel buffers are walked with `chunks_exact(4)`; the slice form also works with the iterator adapters used here
#![allow(clippy::chunks_exact_to_as_chunks)]

mod background;
mod bmp;
mod decode;
mod error;
pub mod gif;
mod ico;
mod jpeg;
mod options;
mod orientation;
mod png;
mod prepare;

pub use background::fill_background;
pub use bmp::{BmpBitDepth, encode_bmp};
pub use decode::{decode_image, decode_image_raw, image_size};
pub use error::CodecError;
pub use ico::{
    ICON_SIZES, IconBitDepth, IconColor, IconEntry, encode_icon_bitmap, encode_icon_entry,
    encode_indexed_png, icon_palette_color, icon_palette_index, wrap_png_as_icon, write_icon,
};
pub use jpeg::{JpegOptions, JpegSubsampling, encode_jpeg};
pub use options::{
    StoredEnum, parse_bmp_bit_depth, parse_jpeg_subsampling, parse_png_bit_depth, parse_png_filter,
};
pub use orientation::{ExifOrientation, apply_exif_orientation, read_exif_orientation};
pub use png::{
    PngBitDepth, PngFilter, PngOptions, PngResult, encode_png, png_chunk, strip_png_chunks,
    strip_png_color_space,
};
pub use prepare::{PrepareSettings, PreparedFormat, PreparedImage, prepare_image, resolve_image_format};
