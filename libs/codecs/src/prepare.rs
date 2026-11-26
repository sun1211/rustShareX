//! `PrepareImage`: encode a capture in the configured format, switching to JPEG when it is over the auto-JPEG limit.
//!
//! Original: `TaskHelpers.PrepareImage` / `SaveImageAsStream`. Ported from: `$TS packages/core/src/features/imaging/prepare-image.ts`
//! and `packages/core/src/features/pipeline/encoding.ts` (the settings come in as [`PrepareSettings`] because this crate
//! sits below `pipeline-plan`).

use crate::background::fill_background;
use crate::bmp::encode_bmp;
use crate::error::CodecError;
use crate::gif::encode_gif;
use crate::jpeg::{JpegOptions, encode_jpeg};
use crate::options::{
    StoredEnum, parse_bmp_bit_depth, parse_jpeg_subsampling, parse_png_bit_depth, parse_png_filter,
};
use crate::png::{PngOptions, encode_png, strip_png_color_space};
use sx_raster::RgbaImage;

/// The `TaskSettingsImage` values (plus the application's strip setting) that drive the encoding.
#[derive(Clone, Debug, PartialEq)]
pub struct PrepareSettings {
    /// Stored format name (`PNG`, `JPEG`, `GIF`, `BMP`; anything else means PNG).
    pub image_format: String,
    /// PNG bit depth name.
    pub png_bit_depth: String,
    /// PNG compression level (clamped to 0..=9).
    pub png_compression_level: i32,
    /// PNG filter as stored.
    pub png_filter: Option<StoredEnum>,
    /// JPEG quality.
    pub jpeg_quality: i32,
    /// JPEG subsampling as stored.
    pub jpeg_subsampling: Option<StoredEnum>,
    /// GIF quality name.
    pub gif_quality: String,
    /// BMP bit depth name.
    pub bmp_bit_depth: String,
    /// Switch big non-JPEG images to JPEG.
    pub auto_use_jpeg: bool,
    /// Size limit in KB (1000 bytes).
    pub auto_use_jpeg_size: u64,
    /// Search the JPEG quality that fits the limit.
    pub auto_jpeg_quality: bool,
    /// Original `PNGStripColorSpaceInformation`.
    pub strip_png_color_space: bool,
}

impl Default for PrepareSettings {
    /// The defaults of the settings schema.
    fn default() -> Self {
        Self {
            image_format: "PNG".to_string(),
            png_bit_depth: "Default".to_string(),
            png_compression_level: 1,
            png_filter: None,
            jpeg_quality: 90,
            jpeg_subsampling: None,
            gif_quality: "Adaptive".to_string(),
            bmp_bit_depth: "Bit24".to_string(),
            auto_use_jpeg: true,
            auto_use_jpeg_size: 2048,
            auto_jpeg_quality: false,
            strip_png_color_space: false,
        }
    }
}

/// The format a prepared image ended up in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreparedFormat {
    /// PNG.
    Png,
    /// JPEG.
    Jpeg,
    /// GIF.
    Gif,
    /// BMP.
    Bmp,
}

/// Encoded bytes with their format and extension.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreparedImage {
    /// The file.
    pub bytes: Vec<u8>,
    /// Its format.
    pub format: PreparedFormat,
    /// Extension without the dot (`jpg` for JPEG).
    pub extension: &'static str,
}

/// An invalid or unknown stored format name means PNG.
pub fn resolve_image_format(name: &str) -> PreparedFormat {
    // Names are matched case-insensitively
    match name.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => PreparedFormat::Jpeg,
        "gif" => PreparedFormat::Gif,
        "bmp" => PreparedFormat::Bmp,
        _ => PreparedFormat::Png,
    }
}

fn extension_of(format: PreparedFormat) -> &'static str {
    match format {
        PreparedFormat::Png => "png",
        PreparedFormat::Jpeg => "jpg",
        PreparedFormat::Gif => "gif",
        PreparedFormat::Bmp => "bmp",
    }
}

/// JPEG over white (JPEG has no alpha).
fn jpeg_on_white(image: &RgbaImage, quality: i32, settings: &PrepareSettings) -> Result<Vec<u8>, CodecError> {
    let filled = fill_background(image, [255, 255, 255])?;
    let subsampling = parse_jpeg_subsampling(settings.jpeg_subsampling.as_ref());
    Ok(encode_jpeg(&filled, &JpegOptions { quality, subsampling }))
}

/// Original: `searchJpegQuality` with the fixed range 100 down to 70 in steps of 2: the first quality that fits, else the lowest tried.
fn search_jpeg_quality(
    image: &RgbaImage,
    limit: usize,
    settings: &PrepareSettings,
) -> Result<Vec<u8>, CodecError> {
    let mut last = Vec::new();
    // Walk from the best quality down
    for quality in (70..=100).rev().step_by(2) {
        last = jpeg_on_white(image, quality, settings)?;
        // The first quality that fits wins
        if last.len() <= limit {
            break;
        }
    }
    Ok(last)
}

/// Encodes `image` per `settings`; PNG over the auto-JPEG limit becomes JPEG on white.
pub fn prepare_image(image: &RgbaImage, settings: &PrepareSettings) -> Result<PreparedImage, CodecError> {
    let format = resolve_image_format(&settings.image_format);
    // Auto-JPEG applies to non-JPEG formats only; the setting is in KB
    let auto = settings.auto_use_jpeg && format != PreparedFormat::Jpeg;
    let limit = usize::try_from(settings.auto_use_jpeg_size.saturating_mul(1000)).unwrap_or(usize::MAX);
    let mut limit_exceeded = false;
    // 1. Encode in the chosen format
    let first = match format {
        PreparedFormat::Png => {
            let options = PngOptions {
                bit_depth: parse_png_bit_depth(&settings.png_bit_depth),
                compression_level: settings.png_compression_level.clamp(0, 9),
                filter: parse_png_filter(settings.png_filter.as_ref()),
                // Stripping changes the size, so the limit is judged on the stripped file instead of inside the encoder
                size_limit: (auto && !settings.strip_png_color_space).then_some(limit),
            };
            let result = encode_png(image, &options)?;
            limit_exceeded = result.limit_exceeded;
            // The encoder either gave bytes (stripped when asked) or stopped at the limit
            match result.bytes {
                Some(bytes) if settings.strip_png_color_space => strip_png_color_space(&bytes),
                Some(bytes) => bytes,
                None => Vec::new(),
            }
        }
        PreparedFormat::Jpeg => jpeg_on_white(image, settings.jpeg_quality, settings)?,
        PreparedFormat::Gif => encode_gif(image, &settings.gif_quality)?,
        PreparedFormat::Bmp => encode_bmp(image, parse_bmp_bit_depth(&settings.bmp_bit_depth)),
    };
    // 2. Only a PNG can be switched, and only when it hit or exceeded the limit
    let switch = auto && format == PreparedFormat::Png && (limit_exceeded || first.len() > limit);
    // Within the limit (or auto-JPEG off): keep the first encode
    if !switch {
        // Done in the chosen format
        return Ok(PreparedImage {
            bytes: first,
            format,
            extension: extension_of(format),
        });
    }
    // 3. Search the quality or use the fixed one
    let bytes = if settings.auto_jpeg_quality {
        search_jpeg_quality(image, limit, settings)?
    } else {
        jpeg_on_white(image, settings.jpeg_quality, settings)?
    };
    Ok(PreparedImage {
        bytes,
        format: PreparedFormat::Jpeg,
        extension: "jpg",
    })
}
