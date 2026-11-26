//! Pixels and bytes shared by platform, libraries, kernel blobs and test-support (convention §7).
//!
//! Original: `System.Drawing.Bitmap` as used by ShareX. Ported from: `$TS interfaces/raster.ts`.

use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Encodings the app writes (`EImageFormat`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ImageFormat {
    /// PNG.
    #[serde(rename = "PNG")]
    Png,
    /// JPEG.
    #[serde(rename = "JPEG")]
    Jpeg,
    /// GIF.
    #[serde(rename = "GIF")]
    Gif,
    /// BMP.
    #[serde(rename = "BMP")]
    Bmp,
}

/// Decoded pixels, 8 bits per channel, straight (non-premultiplied) alpha, row-major, `width * height * 4` bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RgbaImage {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// RGBA bytes.
    pub data: Arc<[u8]>,
}

/// An encoded image file in memory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EncodedImage {
    /// File bytes.
    pub bytes: Arc<[u8]>,
    /// Their encoding.
    pub format: ImageFormat,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_use_the_original_names() {
        assert_eq!(serde_json::to_string(&ImageFormat::Jpeg).unwrap(), "\"JPEG\"");
        assert_eq!(
            serde_json::from_str::<ImageFormat>("\"PNG\"").unwrap(),
            ImageFormat::Png
        );
    }
}
