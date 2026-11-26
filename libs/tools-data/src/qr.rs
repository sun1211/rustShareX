//! QR code encoding and decoding plus the logic of the QR window.
//!
//! Original: `TaskHelpers.GenerateQRCode`, `CheckQRCodeContent`, `BarcodeScan`, `QRCodeViewModel`.
//! Ported from: `$TS packages/core/src/features/tools/qr/{encode,decode,window-logic}.ts`.

use std::collections::HashSet;

use rxing::common::BitMatrix;
use rxing::helpers::detect_multiple_in_luma_with_hints;
use rxing::qrcode::QRCodeWriter;
use rxing::{BarcodeFormat, DecodeHintValue, DecodeHints, EncodeHints, Writer};

use crate::ruler::PixelImage;

/// Version 40 at level L holds 2952 bytes in byte mode.
pub const MAX_QR_CONTENT_BYTES: usize = 2952;

/// The quiet zone in modules.
pub const QR_MARGIN: i32 = 1;

/// The window never makes a code smaller than this.
pub const MIN_QR_SIZE: i32 = 64;

/// Whether the text can be encoded: non-empty and at most 2952 UTF-8 bytes.
pub fn check_qr_content(content: Option<&str>) -> bool {
    // `str::len` counts UTF-8 bytes, which is the limit's unit
    content.is_some_and(|c| !c.is_empty() && c.len() <= MAX_QR_CONTENT_BYTES)
}

/// ZXing writer hints of the original: UTF-8, error correction L and the given quiet zone.
fn hints(margin: i32) -> EncodeHints {
    EncodeHints {
        CharacterSet: Some("UTF-8".to_string()),
        ErrorCorrection: Some("L".to_string()),
        Margin: Some(margin.to_string()),
        ..EncodeHints::default()
    }
}

/// Renders through ZXing's `QRCodeWriter` (the original's writer): `None` for invalid or unencodable text.
fn render(text: &str, size: i32, margin: i32) -> Option<BitMatrix> {
    // Empty or oversized text cannot be encoded
    if !check_qr_content(Some(text)) {
        return None;
    }
    // The writer picks the version and the densest mode itself; a failure (does not fit) is "no image"
    QRCodeWriter
        .encode_with_hints(text, &BarcodeFormat::QR_CODE, size, size, &hints(margin))
        .ok()
}

/// The dark/light matrix of the code (`true` is dark), without quiet zone; `None` when the content is invalid.
pub fn encode_qr_matrix(text: &str) -> Option<Vec<Vec<bool>>> {
    // Margin 0 and a zero size give the bare module matrix
    let bits = render(text, 0, 0)?;
    // Copy the modules into a plain matrix, row by row
    Some(
        (0..bits.getHeight())
            .map(|y| (0..bits.getWidth()).map(|x| bits.get(x, y)).collect())
            .collect(),
    )
}

/// Original: `GenerateQRCode(text, size)`. Black modules on opaque white; like ZXing the result is at least the
/// code plus its quiet zone and otherwise exactly `size` pixels square, with the modules scaled by the largest
/// whole factor that fits and the code centred. `None` when the content is empty or longer than 2952 bytes.
pub fn generate_qr_code(text: &str, size: i32) -> Option<PixelImage> {
    let bits = render(text, size, QR_MARGIN)?;
    let side = i32::try_from(bits.getWidth()).ok()?;
    let height = i32::try_from(bits.getHeight()).ok()?;
    // Start all white (opaque), then blacken the set bits
    let mut data = vec![255u8; (side * height * 4) as usize];
    // Every row of the matrix, then every pixel of the row
    for y in 0..bits.getHeight() {
        // Every pixel of this row
        for x in 0..bits.getWidth() {
            // Only set bits are blackened
            if bits.get(x, y) {
                let at = ((y * bits.getWidth() + x) * 4) as usize;
                data[at] = 0;
                data[at + 1] = 0;
                data[at + 2] = 0;
            }
        }
    }
    Some(PixelImage {
        width: side,
        height,
        data,
    })
}

/// The code as an SVG picture (the QR window's save with the SVG filter): one square per dark module on a white
/// background with the quiet zone, `size` pixels wide. `None` when the content cannot be encoded.
pub fn generate_qr_svg(text: &str, size: i32) -> Option<String> {
    let matrix = encode_qr_matrix(text)?;
    let total = matrix.len() as i32 + QR_MARGIN * 2;
    let side = size.max(total);
    // One path with a unit square per dark module, row by row; the viewBox scales it to the pixel size
    let mut cells = String::new();
    // Every row of the matrix
    for (y, row) in matrix.iter().enumerate() {
        // Every module of the row
        for (x, dark) in row.iter().enumerate() {
            // Only dark modules get a square
            if *dark {
                cells.push_str(&format!(
                    "M{},{}h1v1h-1z",
                    x as i32 + QR_MARGIN,
                    y as i32 + QR_MARGIN
                ));
            }
        }
    }
    Some(format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{side}\" height=\"{side}\" viewBox=\"0 0 {total} {total}\" shape-rendering=\"crispEdges\"><rect width=\"{total}\" height=\"{total}\" fill=\"#ffffff\"/><path d=\"{cells}\" fill=\"#000000\"/></svg>\n"
    ))
}

/// How a scan runs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QrScanOptions {
    /// Accepted for parity with the original; every result is a QR code here.
    pub scan_qr_code_only: bool,
    /// Upper bound on codes per image (a safety net for noisy screenshots); `None` is 16.
    pub max_codes: Option<usize>,
}

const DEFAULT_MAX_CODES: usize = 16;

/// ZXing's `RGBLuminanceSource` weights: (306 r + 601 g + 117 b + 512) / 1024.
fn luma_of(rgba: &[u8]) -> Vec<u8> {
    rgba.as_chunks::<4>()
        .0
        .iter()
        .map(|p| {
            ((306 * u32::from(p[0]) + 601 * u32::from(p[1]) + 117 * u32::from(p[2]) + 0x200) >> 10) as u8
        })
        .collect()
}

/// Original: `BarcodeScan(bitmap)` (ZXing `DecodeMultiple` with TryHarder and TryInverted). Returns the text of
/// every QR code found (non-empty only), or `None` when there is none. QR codes are rotation-invariant, so
/// rotation needs no handling.
pub fn scan_qr_codes(image: &PixelImage, options: &QrScanOptions) -> Option<Vec<String>> {
    let limit = options.max_codes.unwrap_or(DEFAULT_MAX_CODES);
    // 1. A frame whose buffer does not match its size, or an empty one, has nothing to read
    let (width, height) = (
        u32::try_from(image.width).ok()?,
        u32::try_from(image.height).ok()?,
    );
    // An empty image or a buffer of the wrong size has nothing to scan
    if width == 0 || height == 0 || image.data.len() != width as usize * height as usize * 4 {
        return None;
    }
    // 2. QR only, harder search, light-on-dark codes too
    let mut hints = DecodeHints::default()
        .with(DecodeHintValue::PossibleFormats(HashSet::from([
            BarcodeFormat::QR_CODE,
        ])))
        .with(DecodeHintValue::TryHarder(true))
        .with(DecodeHintValue::AlsoInverted(true));
    // 3. A decoder error means "no code", the contract of the original
    let results = detect_multiple_in_luma_with_hints(luma_of(&image.data), width, height, &mut hints).ok()?;
    let found: Vec<String> = results
        .iter()
        .map(|r| r.getText().to_string())
        .filter(|t| !t.is_empty())
        .take(limit)
        .collect();
    // 4. Same contract as the original: nothing read is `None`
    if found.is_empty() { None } else { Some(found) }
}

/// The status messages of the QR window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QrStatusKey {
    /// The text is too long.
    ContentTooLarge,
    /// One code was decoded.
    DecodedOne,
    /// Several codes were decoded.
    DecodedMany,
    /// No code was found.
    NoQrCode,
    /// The code could not be generated.
    UnableGenerate,
    /// The code was saved.
    Saved,
}

impl QrStatusKey {
    /// The key of the original's localised string.
    pub fn key(self) -> &'static str {
        match self {
            Self::ContentTooLarge => "QRCodeViewModel_Content_too_large",
            Self::DecodedOne => "QRCodeViewModel_Decoded_one",
            Self::DecodedMany => "QRCodeViewModel_Decoded_many",
            Self::NoQrCode => "QRCodeViewModel_No_QR_code",
            Self::UnableGenerate => "QRCodeViewModel_Unable_generate",
            Self::Saved => "QRCodeViewModel_QRCode_saved",
        }
    }
}

/// The chosen size, or the space available when it is 0 (automatic), at least 64 (original: `EffectiveSize`).
pub fn effective_qr_size(chosen: i32, available: i32) -> i32 {
    // A positive choice wins, otherwise the available size; never below the minimum
    (if chosen > 0 { chosen } else { available }).max(MIN_QR_SIZE)
}

/// The available size follows the smaller side of the preview area, at least 64.
pub fn available_qr_size(width: f64, height: f64) -> i32 {
    (width.min(height).floor() as i32).max(MIN_QR_SIZE)
}

/// The status while generating.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QrContentStatus {
    /// Whether the text can be encoded.
    pub valid: bool,
    /// The error to show, if any.
    pub status: Option<QrStatusKey>,
}

/// The status while generating: silent for empty text, "content too large" for oversized text.
pub fn qr_content_status(text: &str) -> QrContentStatus {
    // Valid content shows no status
    if check_qr_content(Some(text)) {
        return QrContentStatus {
            valid: true,
            status: None,
        };
    }
    // Empty text is silent; only a non-empty, too long text is an error
    QrContentStatus {
        valid: false,
        // Empty text has no status, oversized text is too large
        status: if text.is_empty() {
            None
        } else {
            Some(QrStatusKey::ContentTooLarge)
        },
    }
}

/// What the window shows after a scan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScanDescription {
    /// The decoded texts joined by a blank line.
    pub text: String,
    /// The status message.
    pub status: QrStatusKey,
    /// How many codes were found.
    pub count: usize,
}

/// Results joined by a blank line, with a count message or "no QR code" (original: `ApplyScanResultsAsync`).
pub fn describe_scan_results(results: Option<&[String]>, new_line: &str) -> ScanDescription {
    // Nothing found
    let Some(found) = results.filter(|r| !r.is_empty()) else {
        return ScanDescription {
            text: String::new(),
            status: QrStatusKey::NoQrCode,
            count: 0,
        };
    };
    ScanDescription {
        text: found.join(&format!("{new_line}{new_line}")),
        // One code reads "decoded", several read "decoded many"
        status: if found.len() == 1 {
            QrStatusKey::DecodedOne
        } else {
            QrStatusKey::DecodedMany
        },
        count: found.len(),
    }
}

/// An explicit text wins; otherwise a valid clipboard text prefills the window (original: `OpenQRCode`).
pub fn initial_qr_text(text: Option<&str>, clipboard: Option<&str>) -> Option<String> {
    match text {
        Some(t) => Some(t.to_string()),
        None if check_qr_content(clipboard) => clipboard.map(str::to_string),
        None => None,
    }
}
