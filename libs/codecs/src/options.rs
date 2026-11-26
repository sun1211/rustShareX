//! Stored-setting values to encoder options. The generated settings keep `ImagePNGFilter` and `ImageJPEGSubsampling` opaque
//! (the original serializes SkiaSharp enums), so a name or a number is accepted and unknown values fall back to the default.
//!
//! Original: `GetPNGEncoderOptions` / `GetJPEGEncoderOptions`. Ported from: `$TS packages/core/src/formats/image/options.ts`.

use crate::bmp::BmpBitDepth;
use crate::jpeg::JpegSubsampling;
use crate::png::{PngBitDepth, PngFilter};

/// A stored opaque enum: the number or the member name it was saved as.
#[derive(Debug, Clone, PartialEq)]
pub enum StoredEnum {
    /// Saved as its numeric value.
    Number(i64),
    /// Saved as its member name.
    Name(String),
}

/// Original: `GetPNGEncoderOptions`: exactly one of the five filter flags is used as is, anything else means all filters.
pub fn parse_png_filter(value: Option<&StoredEnum>) -> PngFilter {
    // Numbers match the SKPngEncoderFilterFlags values, strings the member names
    match value {
        Some(StoredEnum::Number(0x08)) => PngFilter::None,
        Some(StoredEnum::Number(0x10)) => PngFilter::Sub,
        Some(StoredEnum::Number(0x20)) => PngFilter::Up,
        Some(StoredEnum::Number(0x40)) => PngFilter::Avg,
        Some(StoredEnum::Number(0x80)) => PngFilter::Paeth,
        Some(StoredEnum::Name(name)) => match name.to_lowercase().as_str() {
            "none" => PngFilter::None,
            "sub" => PngFilter::Sub,
            "up" => PngFilter::Up,
            "avg" => PngFilter::Avg,
            "paeth" => PngFilter::Paeth,
            _ => PngFilter::All,
        },
        Some(StoredEnum::Number(_)) | None => PngFilter::All,
    }
}

/// Original: `GetJPEGEncoderOptions`: an undefined enum value falls back to 4:2:0.
pub fn parse_jpeg_subsampling(value: Option<&StoredEnum>) -> JpegSubsampling {
    // SKJpegEncoderDownsample: Downsample420 = 0, Downsample422 = 1, Downsample444 = 2
    match value {
        Some(StoredEnum::Number(1)) => JpegSubsampling::S422,
        Some(StoredEnum::Number(2)) => JpegSubsampling::S444,
        // A name such as "Downsample444" or a bare "444": only the digits count
        Some(StoredEnum::Name(name)) => {
            let digits: String = name.chars().filter(char::is_ascii_digit).collect();
            // Only the digits of the name matter
            match digits.as_str() {
                "422" => JpegSubsampling::S422,
                "444" => JpegSubsampling::S444,
                _ => JpegSubsampling::S420,
            }
        }
        Some(StoredEnum::Number(_)) | None => JpegSubsampling::S420,
    }
}

/// Stored `PNGBitDepth` name to the writer option (unknown names behave like `Default`).
pub fn parse_png_bit_depth(value: &str) -> PngBitDepth {
    // Names are case-insensitive
    match value.to_lowercase().as_str() {
        "automatic" => PngBitDepth::Automatic,
        "bit32" => PngBitDepth::Bit32,
        "bit24" => PngBitDepth::Bit24,
        _ => PngBitDepth::Default,
    }
}

/// Stored `BMPBitDepth` name to the writer option (unknown names behave like `Bit24`, the original default).
pub fn parse_bmp_bit_depth(value: &str) -> BmpBitDepth {
    // Names are case-insensitive
    match value.to_lowercase().as_str() {
        "automatic" => BmpBitDepth::Automatic,
        "bit32" => BmpBitDepth::Bit32,
        _ => BmpBitDepth::Bit24,
    }
}
