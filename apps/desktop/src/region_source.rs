//! The region source of OCR, the QR tool and Analyze image (R-03): the same freeze, overlay pick and crop as a region
//! capture, handed over as a PNG.
//!
//! Original: `RegionCaptureForm` as the OCR, QR and Analyze image jobs use it (`TaskHelpers.OCRImage`,
//! `QRCodeForm.ScanRegion`). Ported from: `$TS` `apps/desktop/src/main/{ocr-host,qr-window,analyze-host}.ts` (the region
//! pick of each tool).
//!
//! [`DesktopRegion::region_png`] waits for the user (the overlay's answer), so a caller must not be the UI thread: the
//! overlay is drawn by it. The tools call it from a worker thread.

use std::sync::Arc;
use sx_contracts::cancel::CancelToken;
use sx_contracts::image::RgbaImage;
use sx_feature_capture::overlay::hub::OverlayHub;
use sx_feature_capture::overlay::options::RegionCaptureOptions;
use sx_feature_capture::pixels::{crop, stitch};
use sx_feature_capture::ports::{RegionSelector, SelectMode, SelectRequest};
use sx_feature_tools_data::ocr::real::RegionPng;
use sx_geometry::{Physical, Rect};
use sx_platform::bundle::Platform;
use sx_platform::capture::{CapturedFrame, DisplayCaptureRequest, ScreenCapturer};

/// Picks a screen region over the shared overlay and returns its pixels as PNG.
pub struct DesktopRegion {
    capturer: Arc<dyn ScreenCapturer>,
    overlay: Arc<OverlayHub>,
}

impl DesktopRegion {
    /// A source over the platform's capturer and the shared overlay.
    pub fn new(platform: &Platform, overlay: Arc<OverlayHub>) -> Self {
        Self {
            capturer: Arc::clone(&platform.capturer),
            overlay,
        }
    }
}

impl RegionPng for DesktopRegion {
    fn region_png(&self) -> Option<Vec<u8>> {
        // 1. The overlay fetches its window rectangles while the screen is grabbed, as the capture flow does
        self.overlay.prepare();
        // 2. Freeze every display; no permission or a failed grab leaves nothing to pick on
        let frames = self
            .capturer
            .capture_displays(
                &DisplayCaptureRequest {
                    display_ids: None,
                    include_cursor: false,
                    max_pixels: None,
                },
                &CancelToken::default(),
            )
            .ok()?;
        let options = RegionCaptureOptions::default();
        // 3. Ask the user for a rectangle: no annotation (the tool reads pixels), and a cancel ends the job
        let selection = self.overlay.select(&SelectRequest {
            frames: &frames,
            mode: SelectMode::Rectangle,
            allow_annotation: false,
            live: false,
            options: &options,
            last_region: None,
        })?;
        // 4. Cut the rectangle out of the frozen frames and encode it
        let image = cut_region(&frames, selection.rect)?;
        encode_png(&image)
    }
}

/// The pixels of `rect` (physical virtual-screen pixels) out of the frames it touches; a rectangle across displays is
/// joined first. `None` when no frame lies under it.
fn cut_region(frames: &[CapturedFrame], rect: Rect<Physical>) -> Option<RgbaImage> {
    // Only the displays the rectangle touches are joined, so a region on one screen never stitches the others
    let touched: Vec<CapturedFrame> = frames
        .iter()
        .filter(|frame| !frame.bounds.intersect(&rect).is_empty())
        .cloned()
        .collect();
    // No display under the rectangle: nothing to cut
    if touched.is_empty() {
        return None;
    }
    let (joined, bounds) = stitch(&touched)?;
    // Physical pixels in, physical pixels out: the picture keeps the screen's own resolution
    crop(&joined, (bounds.x, bounds.y), rect)
}

/// The PNG bytes of a picture; `None` when it cannot be encoded.
fn encode_png(image: &RgbaImage) -> Option<Vec<u8>> {
    // The capture's picture type becomes the codec's (the same bytes, a buffer that must match the size)
    let raster = sx_raster::RgbaImage::new(image.width, image.height, image.data.to_vec()).ok()?;
    // Without a size limit the bytes are always there
    sx_codecs::encode_png(&raster, &sx_codecs::PngOptions::default())
        .ok()?
        .bytes
}
