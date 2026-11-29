//! The QR code tool (original `QRCodeViewModel`): generate a code from text, copy, save or upload it, and read codes
//! from a file, the screen or a region. Encoding and decoding are pure (`sx_tools_data::qr`); this service reaches the
//! files, the clipboard, the screen and the workflow.
//! Ported from: `$TS packages/core/src/services/qr-tool-service.ts`.

use std::path::Path;
use std::sync::Arc;
use sx_codecs::{BmpBitDepth, JpegOptions, PngOptions, decode_image, encode_bmp, encode_jpeg, encode_png};
use sx_platform::clipboard::Clipboard;
use sx_platform::fs::FileSystem;
use sx_raster::RgbaImage;
use sx_tools_data::qr::{
    QrScanOptions, QrStatusKey, ScanDescription, describe_scan_results, effective_qr_size, generate_qr_code,
    generate_qr_svg, initial_qr_text, qr_content_status, scan_qr_codes,
};
use sx_tools_data::ruler::PixelImage;

/// What the service takes from outside the files and the clipboard.
pub trait QrEnv: Send + Sync {
    /// The whole screen as pixels (scan screen); `None` when it cannot be captured.
    fn capture_screen(&self) -> Option<RgbaImage>;
    /// A region chosen in the overlay as pixels; `None` when cancelled.
    fn capture_region(&self) -> Option<RgbaImage>;
    /// Hands the code picture to the after-capture workflow.
    fn run_image_task(&self, png: &[u8]);
}

/// The outcome of generating.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QrGenerated {
    /// A code: its PNG and side.
    Code {
        /// The PNG file.
        png: Vec<u8>,
        /// The side in pixels.
        side: u32,
    },
    /// No code, with the status that says why (empty text says nothing).
    Refused(Option<QrStatusKey>),
}

/// The QR tool over files, clipboard and environment.
#[derive(Clone)]
pub struct QrService {
    fs: Arc<dyn FileSystem>,
    clipboard: Arc<dyn Clipboard>,
    env: Arc<dyn QrEnv>,
}

/// A pixel picture of the codec's image.
fn to_pixels(image: &RgbaImage) -> PixelImage {
    PixelImage {
        width: image.width() as i32,
        height: image.height() as i32,
        data: image.data().to_vec(),
    }
}

/// The codec image of a pixel picture.
fn from_pixels(image: PixelImage) -> Option<RgbaImage> {
    RgbaImage::new(image.width.max(0) as u32, image.height.max(0) as u32, image.data).ok()
}

/// The lower-case extension of `path` without the dot.
fn extension_of(path: &str) -> String {
    // Everything after the last dot, or nothing
    path.rsplit_once('.')
        .map(|(_, e)| e.to_lowercase())
        .unwrap_or_default()
}

impl QrService {
    /// A service over the given edges.
    pub fn new(fs: Arc<dyn FileSystem>, clipboard: Arc<dyn Clipboard>, env: Arc<dyn QrEnv>) -> Self {
        Self { fs, clipboard, env }
    }

    /// The text the window opens with: the given text, else valid clipboard text.
    pub fn initial_text(&self, given: Option<&str>) -> Option<String> {
        let clip = self.clipboard.read_text().ok().flatten();
        initial_qr_text(given, clip.as_deref())
    }

    /// The code picture of `text`, `None` for invalid content.
    fn image(&self, text: &str, chosen: i32, available: i32) -> Option<RgbaImage> {
        // Empty or oversized text has no code
        if !qr_content_status(text).valid {
            return None;
        }
        generate_qr_code(text, effective_qr_size(chosen, available)).and_then(from_pixels)
    }

    /// The PNG of a picture.
    fn png(image: &RgbaImage) -> Vec<u8> {
        encode_png(image, &PngOptions::default())
            .ok()
            .and_then(|r| r.bytes)
            .unwrap_or_default()
    }

    /// Generates the code, or says why not.
    pub fn generate(&self, text: &str, chosen: i32, available: i32) -> QrGenerated {
        let content = qr_content_status(text);
        // Empty or oversized text has no code; the status says why
        if !content.valid {
            return QrGenerated::Refused(content.status);
        }
        // The encoder may still refuse the content
        let Some(image) = self.image(text, chosen, available) else {
            return QrGenerated::Refused(Some(QrStatusKey::UnableGenerate));
        };
        QrGenerated::Code {
            png: Self::png(&image),
            side: image.width(),
        }
    }

    /// Puts the code on the clipboard; false without a code.
    pub fn copy(&self, text: &str, chosen: i32, available: i32) -> bool {
        // Nothing to copy without a code
        let QrGenerated::Code { png, .. } = self.generate(text, chosen, available) else {
            return false;
        };
        self.clipboard.write_image(&png).is_ok()
    }

    /// Writes the code by the extension of `path` (png, jpg, bmp, svg); false when it cannot be encoded or written.
    pub fn save(&self, text: &str, chosen: i32, available: i32, path: &str) -> bool {
        let size = effective_qr_size(chosen, available);
        // SVG is drawn from the module matrix, the others from the pixel picture
        let bytes = match extension_of(path).as_str() {
            "svg" => qr_content_status(text)
                .valid
                .then(|| generate_qr_svg(text, size))
                .flatten()
                .map(String::into_bytes),
            "jpg" | "jpeg" => self.image(text, chosen, available).map(|i| {
                encode_jpeg(
                    &i,
                    &JpegOptions {
                        quality: 100,
                        ..JpegOptions::default()
                    },
                )
            }),
            "bmp" => self
                .image(text, chosen, available)
                .map(|i| encode_bmp(&i, BmpBitDepth::default())),
            _ => self.image(text, chosen, available).map(|i| Self::png(&i)),
        };
        // Invalid content has no picture to save
        let Some(bytes) = bytes else {
            return false;
        };
        self.fs.write_atomic(Path::new(path), &bytes, false).is_ok()
    }

    /// Hands the code to the after-capture workflow; false without a code.
    pub fn upload(&self, text: &str, chosen: i32, available: i32) -> bool {
        // Nothing to upload without a code
        let QrGenerated::Code { png, .. } = self.generate(text, chosen, available) else {
            return false;
        };
        self.env.run_image_task(&png);
        true
    }

    /// Reads the codes of a picture; no picture finds none.
    fn scan(image: Option<&RgbaImage>) -> ScanDescription {
        let found = image.and_then(|i| scan_qr_codes(&to_pixels(i), &QrScanOptions::default()));
        describe_scan_results(found.as_deref(), "\n")
    }

    /// Reads the codes of a file; an unreadable file finds none.
    pub fn scan_image(&self, path: &str) -> ScanDescription {
        let image = self
            .fs
            .read(Path::new(path))
            .ok()
            .and_then(|b| decode_image(&b, true).ok());
        Self::scan(image.as_ref())
    }

    /// Reads the codes of the screen.
    pub fn scan_screen(&self) -> Option<ScanDescription> {
        Some(Self::scan(self.env.capture_screen().as_ref()))
    }

    /// Reads the codes of a region; a cancelled overlay changes nothing.
    pub fn scan_region(&self) -> Option<ScanDescription> {
        let image = self.env.capture_region()?;
        Some(Self::scan(Some(&image)))
    }
}
