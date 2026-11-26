//! Container detection, names, MIME types and the file-size text.
//!
//! Original: `MetadataFormat`, `MetadataFormatDetector`, `MetadataFormatExtensions`.
//! Ported from: `$TS packages/core/src/formats/metadata/collector.ts` (second half).

use crate::bytes::{starts_with_at, sub};
use crate::number_format::{format_count, to_decimal_string};

/// Original: `MetadataFormat`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MetadataFormat {
    /// No known signature.
    Unknown,
    /// JPEG / JFIF / EXIF.
    Jpeg,
    /// PNG.
    Png,
    /// GIF87a / GIF89a.
    Gif,
    /// Windows bitmap.
    Bmp,
    /// TIFF (either byte order).
    Tiff,
    /// WebP (RIFF).
    WebP,
    /// Windows icon or cursor.
    Icon,
    /// MP4, QuickTime, 3GPP, HEIF, AVIF.
    IsoBaseMedia,
    /// Matroska / WebM.
    Matroska,
    /// AVI (RIFF).
    Avi,
    /// ASF / WMV / WMA.
    Asf,
}

/// The ASF header-object GUID as stored on disk.
const ASF_HEADER_GUID: [u8; 16] = [
    0x30, 0x26, 0xb2, 0x75, 0x8e, 0x66, 0xcf, 0x11, 0xa6, 0xd9, 0x00, 0xaa, 0x00, 0x62, 0xce, 0x6c,
];

/// Original: `MetadataFormatDetector.Detect`: from the first 32 bytes, with a `.mov` extension fallback.
pub fn detect_metadata_format(header: &[u8], extension: &str) -> MetadataFormat {
    let h = sub(header, 0, 32);
    let is = |bytes: &[u8], at: usize| starts_with_at(h, bytes, at);
    // Signature checks in the original's order: images first, then containers
    // Old QuickTime files start with a moov/mdat/wide/free box and have no ftyp
    let old_quicktime = extension.eq_ignore_ascii_case(".mov")
        && h.len() >= 8
        && [&b"moov"[..], b"mdat", b"wide", b"free"].iter().any(|t| is(t, 4));
    // One (matches, format) row per signature, in the original's order
    let signatures = [
        (is(&[0xff, 0xd8], 0), MetadataFormat::Jpeg),
        (
            is(&[0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a], 0),
            MetadataFormat::Png,
        ),
        (is(b"GIF87a", 0) || is(b"GIF89a", 0), MetadataFormat::Gif),
        (is(b"BM", 0), MetadataFormat::Bmp),
        (
            is(&[0x49, 0x49, 0x2a, 0x00], 0) || is(&[0x4d, 0x4d, 0x00, 0x2a], 0),
            MetadataFormat::Tiff,
        ),
        (
            h.len() >= 12 && is(b"RIFF", 0) && is(b"WEBP", 8),
            MetadataFormat::WebP,
        ),
        (
            h.len() >= 12 && is(b"RIFF", 0) && is(b"AVI ", 8),
            MetadataFormat::Avi,
        ),
        (
            is(&[0x00, 0x00, 0x01, 0x00], 0) || is(&[0x00, 0x00, 0x02, 0x00], 0),
            MetadataFormat::Icon,
        ),
        (is(&[0x1a, 0x45, 0xdf, 0xa3], 0), MetadataFormat::Matroska),
        (is(&ASF_HEADER_GUID, 0), MetadataFormat::Asf),
        (h.len() >= 12 && is(b"ftyp", 4), MetadataFormat::IsoBaseMedia),
        (old_quicktime, MetadataFormat::IsoBaseMedia),
    ];
    // The first matching row decides; no match is unknown
    signatures
        .iter()
        .find(|(matches, _)| *matches)
        .map_or(MetadataFormat::Unknown, |(_, format)| *format)
}

/// Original: `GetFormatName`.
pub fn metadata_format_name(format: MetadataFormat, extension: &str) -> String {
    let name = match format {
        MetadataFormat::Jpeg => "JPEG",
        MetadataFormat::Png => "PNG",
        MetadataFormat::Gif => "GIF",
        MetadataFormat::Bmp => "BMP",
        MetadataFormat::Tiff => "TIFF",
        MetadataFormat::WebP => "WebP",
        MetadataFormat::Icon => "Windows icon",
        MetadataFormat::Matroska => "Matroska / WebM",
        MetadataFormat::Avi => "AVI",
        MetadataFormat::Asf => "ASF / Windows Media",
        // The extension decides which member of the ISO family it is
        MetadataFormat::IsoBaseMedia => match extension.to_ascii_lowercase().as_str() {
            ".mov" => "QuickTime",
            ".3gp" | ".3g2" => "3GPP",
            ".heic" | ".heif" => "HEIF",
            ".avif" => "AVIF",
            _ => "ISO Base Media",
        },
        MetadataFormat::Unknown => "Unknown",
    };
    name.to_owned()
}

/// Original: `GetMimeType`.
pub fn metadata_mime_type(format: MetadataFormat, extension: &str) -> String {
    let mime = match format {
        MetadataFormat::Jpeg => "image/jpeg",
        MetadataFormat::Png => "image/png",
        MetadataFormat::Gif => "image/gif",
        MetadataFormat::Bmp => "image/bmp",
        MetadataFormat::Tiff => "image/tiff",
        MetadataFormat::WebP => "image/webp",
        MetadataFormat::Icon => "image/x-icon",
        MetadataFormat::Matroska => "video/x-matroska",
        MetadataFormat::Avi => "video/x-msvideo",
        MetadataFormat::Asf => "video/x-ms-asf",
        // The extension decides which member of the ISO family it is
        MetadataFormat::IsoBaseMedia => match extension.to_ascii_lowercase().as_str() {
            ".mov" => "video/quicktime",
            ".3gp" => "video/3gpp",
            ".3g2" => "video/3gpp2",
            ".heic" | ".heif" => "image/heif",
            ".avif" => "image/avif",
            _ => "video/mp4",
        },
        MetadataFormat::Unknown => "application/octet-stream",
    };
    mime.to_owned()
}

/// Original: `FormatFileSize`: `1.5 KiB (1,536 bytes)`.
pub fn format_metadata_file_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    // Exact until the f64 conversion; the unit text only needs two decimals
    let mut size = bytes as f64;
    let mut unit = 0_usize;
    // Divide by 1024 until the value is below one unit
    while size >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    // Plain bytes carry no exact-count suffix
    if unit == 0 {
        return format!("{bytes} B");
    }
    // `0.##`: up to two decimals, trailing zeros dropped
    let fixed = to_decimal_string(size, 2);
    // `0.##`: trailing zeros after the point are dropped
    let trimmed = if fixed.contains('.') {
        fixed.trim_end_matches('0').trim_end_matches('.')
    } else {
        fixed.as_str()
    };
    format!(
        "{trimmed} {} ({} bytes)",
        UNITS.get(unit).copied().unwrap_or("B"),
        format_count(i128::from(bytes))
    )
}
