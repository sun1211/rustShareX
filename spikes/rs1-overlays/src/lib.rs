//! RS1 shared code: per-display grabbing with three macOS back-ends and the logical → physical crop maths.

use std::time::Instant;

/// One captured display: geometry in points (global, top-left origin) and pixels as RGBA8.
pub struct Grab {
    pub display_id: u32,
    pub x: f64,
    pub y: f64,
    pub w_pt: f64,
    pub h_pt: f64,
    pub scale: f64,
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
    /// Wall time of the capture call including the conversion to RGBA.
    pub millis: f64,
}

/// Display geometry known before any capture (from CoreGraphics).
#[derive(Clone, Debug)]
pub struct DisplayInfo {
    pub id: u32,
    pub x: f64,
    pub y: f64,
    pub w_pt: f64,
    pub h_pt: f64,
    pub pixels_w: usize,
    pub pixels_h: usize,
    pub scale: f64,
    pub main: bool,
}

#[cfg(target_os = "macos")]
pub fn displays() -> Vec<DisplayInfo> {
    use core_graphics::display::CGDisplay;
    let ids = CGDisplay::active_displays().unwrap_or_default();
    ids.into_iter()
        .map(|id| {
            let d = CGDisplay::new(id);
            let b = d.bounds();
            // Pixel size of the display's current mode divided by its size in points is the backing scale factor.
            let (pw, ph) = (d.pixels_wide() as usize, d.pixels_high() as usize);
            DisplayInfo {
                id,
                x: b.origin.x,
                y: b.origin.y,
                w_pt: b.size.width,
                h_pt: b.size.height,
                pixels_w: pw,
                pixels_h: ph,
                scale: pw as f64 / b.size.width,
                main: d.is_main(),
            }
        })
        .collect()
}

/// Converts a BGRA (premultiplied-first, little endian) CGImage buffer with row padding to tight RGBA.
#[cfg(target_os = "macos")]
fn bgra_to_rgba(data: &[u8], width: usize, height: usize, bytes_per_row: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(width * height * 4);
    for row in data.chunks_exact(bytes_per_row).take(height) {
        // Drop the padding at the end of each row, then swap the B and R channels.
        for px in row[..width * 4].chunks_exact(4) {
            out.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
        }
    }
    out
}

/// Hand-written `CGDisplayCreateImage` capture (deprecated by Apple but still present).
#[cfg(target_os = "macos")]
pub fn grab_cgdisplay(info: &DisplayInfo) -> Result<Grab, String> {
    use core_graphics::display::CGDisplay;
    let t = Instant::now();
    let img = CGDisplay::new(info.id).image().ok_or("CGDisplayCreateImage returned null")?;
    let (w, h, bpr) = (img.width(), img.height(), img.bytes_per_row());
    let data = img.data();
    let rgba = bgra_to_rgba(data.bytes(), w, h, bpr);
    Ok(finish(info, w, h, rgba, t))
}

/// `xcap` capture (uses `CGWindowListCreateImage` on macOS in 0.9).
pub fn grab_xcap(info: &DisplayInfo) -> Result<Grab, String> {
    let t = Instant::now();
    let monitor = xcap::Monitor::all()
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|m| m.id().ok() == Some(info.id))
        .ok_or("monitor not found in xcap")?;
    let img = monitor.capture_image().map_err(|e| e.to_string())?;
    let (w, h) = (img.width() as usize, img.height() as usize);
    Ok(finish(info, w, h, img.into_raw(), t))
}

/// ScreenCaptureKit one-shot screenshot (`SCScreenshotManager`), the API Apple recommends since macOS 14.
#[cfg(target_os = "macos")]
pub fn grab_sck(info: &DisplayInfo) -> Result<Grab, String> {
    use screencapturekit::prelude::*;
    use screencapturekit::screenshot_manager::{CGImageExt, SCScreenshotManager};
    let t = Instant::now();
    let content = SCShareableContent::get().map_err(|e| e.to_string())?;
    let display = content
        .displays()
        .into_iter()
        .find(|d| d.display_id() == info.id)
        .ok_or("display not in SCShareableContent")?;
    let filter = SCContentFilter::create().with_display(&display).with_excluding_windows(&[]).build().map_err(|e| e.to_string())?;
    let config = SCStreamConfiguration::new()
        .with_width(info.pixels_w as u32)
        .with_height(info.pixels_h as u32)
        .with_shows_cursor(false);
    let image = SCScreenshotManager::capture_image(&filter, &config).map_err(|e| e.to_string())?;
    let (w, h) = (image.width(), image.height());
    let rgba = image.rgba_data().map_err(|e| e.to_string())?;
    Ok(finish(info, w, h, rgba, t))
}

fn finish(info: &DisplayInfo, width: usize, height: usize, rgba: Vec<u8>, t: Instant) -> Grab {
    Grab {
        display_id: info.id,
        x: info.x,
        y: info.y,
        w_pt: info.w_pt,
        h_pt: info.h_pt,
        scale: info.scale,
        width,
        height,
        rgba,
        millis: t.elapsed().as_secs_f64() * 1000.0,
    }
}

/// Physical pixel rectangle `(x, y, w, h)` of a selection given in logical points inside one display.
///
/// The origin rounds down and the far edge rounds up, so a selection never loses a pixel it touches; the result is
/// clamped to the image.
pub fn crop_rect(sel_pt: (f64, f64, f64, f64), scale: f64, img_w: usize, img_h: usize) -> (usize, usize, usize, usize) {
    let (x, y, w, h) = sel_pt;
    // Convert both corners to pixels, flooring the near corner and ceiling the far corner.
    let x0 = (x * scale).floor().max(0.0) as usize;
    let y0 = (y * scale).floor().max(0.0) as usize;
    let x1 = (((x + w) * scale).ceil() as usize).min(img_w);
    let y1 = (((y + h) * scale).ceil() as usize).min(img_h);
    (x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0))
}

/// Copies the pixel rectangle out of a tight RGBA buffer.
pub fn crop_rgba(rgba: &[u8], img_w: usize, rect: (usize, usize, usize, usize)) -> Vec<u8> {
    let (x, y, w, h) = rect;
    let mut out = Vec::with_capacity(w * h * 4);
    for row in y..y + h {
        // One row of the crop is a contiguous run in the source.
        let start = (row * img_w + x) * 4;
        out.extend_from_slice(&rgba[start..start + w * 4]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crop_rect_scale_one_is_identity() {
        assert_eq!(crop_rect((10.0, 20.0, 30.0, 40.0), 1.0, 100, 100), (10, 20, 30, 40));
    }

    #[test]
    fn crop_rect_retina_doubles_and_keeps_touched_pixels() {
        // A half-point origin lands on a pixel boundary at 2x; 10.25 pt wide covers 20.5 px, so 21 px are touched.
        assert_eq!(crop_rect((0.5, 0.0, 10.25, 1.0), 2.0, 100, 100), (1, 0, 21, 2));
    }

    #[test]
    fn crop_rect_clamps_to_the_image() {
        assert_eq!(crop_rect((90.0, 90.0, 50.0, 50.0), 1.0, 100, 100), (90, 90, 10, 10));
    }

    #[test]
    fn crop_rgba_copies_the_right_rows() {
        // 3x2 image where each pixel's red channel is its index.
        let img: Vec<u8> = (0..6u8).flat_map(|i| [i, 0, 0, 255]).collect();
        assert_eq!(crop_rgba(&img, 3, (1, 1, 2, 1)), vec![4, 0, 0, 255, 5, 0, 0, 255]);
    }
}
