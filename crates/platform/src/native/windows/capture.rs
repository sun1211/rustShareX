//! `ScreenCapturer` on Windows: GDI `BitBlt` of the virtual screen (R5-02).
//!
//! Original: `Screenshot.CaptureRectangle` (GDI `BitBlt` of the virtual screen). A window capture is the screen inside the
//! window's visible rectangle, so windows in front of it show; a transparent window capture is `Unsupported`.

use super::WindowsPlatform;
use super::inspector::{client_rect, find_window, frame_rect, own_windows};
use super::support::{
    MemoryBitmap, PhysicalCoords, Screen, ScreenDc, last_error, os_error, overlap, physical, screens,
};
use crate::capture::{
    CaptureSupport, CapturedFrame, CursorSource, DisplayCaptureRequest, OwnWindowRequest, ScreenCapturer,
    WindowCaptureRequest,
};
use crate::error::{PlatformError, PlatformResult};
use crate::with_cursor::draw_cursor;
use sx_contracts::cancel::Cancel;
use sx_contracts::image::RgbaImage;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{
    BitBlt, CAPTUREBLT, MONITOR_DEFAULTTONEAREST, MonitorFromWindow, SRCCOPY,
};
use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};

/// `PW_RENDERFULLCONTENT`: the window's picture as the desktop composes it, which includes GPU-drawn content.
const RENDER_FULL_CONTENT: PRINT_WINDOW_FLAGS = PRINT_WINDOW_FLAGS(2);

/// How far (in points) a window's rectangle may be from the one asked for and still be that window (as on macOS).
const OWN_WINDOW_TOLERANCE: f64 = 2.0;

/// The pixels of a rectangle of the virtual screen.
fn grab(rect: &RECT) -> PlatformResult<RgbaImage> {
    let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
    let picture = MemoryBitmap::new(width, height)?;
    let screen = ScreenDc::open()?;
    // CAPTUREBLT includes layered (see-through) windows
    // SAFETY: both contexts are live and the target is `width` x `height`
    unsafe {
        BitBlt(
            picture.dc(),
            0,
            0,
            width,
            height,
            Some(screen.0),
            rect.left,
            rect.top,
            SRCCOPY | CAPTUREBLT,
        )
    }
    .map_err(|e| os_error("BitBlt", &e))?;
    picture.opaque()
}

/// The part of `rect` a request with `max_pixels` reads: the top-left corner, at most `limit` pixels on a side.
fn corner(rect: &RECT, limit: Option<u32>) -> RECT {
    // No limit reads the whole rectangle, and so does one beyond the i32 range
    let limit = limit.and_then(|l| i32::try_from(l).ok()).unwrap_or(i32::MAX);
    RECT {
        right: rect.left.saturating_add(limit).min(rect.right),
        bottom: rect.top.saturating_add(limit).min(rect.bottom),
        ..*rect
    }
}

/// `image` (at `rect`) with the pointer drawn in; a pointer that is hidden or cannot be read leaves it as grabbed.
fn with_pointer(rect: &RECT, image: RgbaImage) -> RgbaImage {
    // The picture matters more than the pointer
    match WindowsPlatform.snapshot() {
        Ok(Some(cursor)) => draw_cursor(&image, (i64::from(rect.left), i64::from(rect.top)), &cursor),
        Ok(None) | Err(_) => image,
    }
}

/// The smallest rectangle around all monitors: what a grab can read.
fn virtual_screen(all: &[Screen]) -> Option<RECT> {
    all.iter().map(|s| s.rect).reduce(|a, b| RECT {
        left: a.left.min(b.left),
        top: a.top.min(b.top),
        right: a.right.max(b.right),
        bottom: a.bottom.max(b.bottom),
    })
}

/// Whether a window at `rect` (physical) on a monitor of `scale` sits at `outer` (points: x, y, width, height).
fn sits_at(rect: &RECT, scale: f64, outer: [f64; 4]) -> bool {
    let bounds = physical(rect);
    // Position and size each within the tolerance
    [bounds.x, bounds.y, bounds.width, bounds.height]
        .iter()
        .zip(outer)
        .all(|(pixels, points)| (pixels / scale - points).abs() <= OWN_WINDOW_TOLERANCE)
}

impl ScreenCapturer for WindowsPlatform {
    fn supports(&self) -> Vec<CaptureSupport> {
        vec![
            CaptureSupport::Displays,
            CaptureSupport::Window,
            CaptureSupport::Cursor,
        ]
    }

    fn capture_displays(
        &self,
        request: &DisplayCaptureRequest,
        cancel: &dyn Cancel,
    ) -> PlatformResult<Vec<CapturedFrame>> {
        // A cancelled request does no work at all
        if cancel.is_cancelled() {
            return Err(PlatformError::Cancelled);
        }
        // No pixels at all is a bad request
        if request.max_pixels == Some(0) {
            return Err(PlatformError::Invalid("max_pixels must be positive".into()));
        }
        let _coords = PhysicalCoords::enter();
        let all = screens()?;
        // Which displays: all of them, or the requested ids (an unknown id fails before any pixel is read)
        let wanted: Vec<&Screen> = match &request.display_ids {
            None => all.iter().collect(),
            Some(ids) => ids
                .iter()
                .map(|id| {
                    all.iter()
                        .find(|s| &s.info.id == id)
                        .ok_or_else(|| PlatformError::NotFound(format!("display {id}")))
                })
                .collect::<PlatformResult<_>>()?,
        };
        let mut frames = Vec::with_capacity(wanted.len());
        // One frame per display
        for screen in wanted {
            // Cancelling between displays stops the remaining grabs
            if cancel.is_cancelled() {
                return Err(PlatformError::Cancelled);
            }
            let mut image = grab(&corner(&screen.rect, request.max_pixels))?;
            // The pointer is not part of the grab, so it is drawn when asked for (not into a cut corner)
            if request.include_cursor && request.max_pixels.is_none() {
                image = with_pointer(&screen.rect, image);
            }
            frames.push(CapturedFrame {
                image,
                bounds: screen.info.bounds,
                scale_factor: screen.info.scale_factor,
            });
        }
        Ok(frames)
    }

    fn capture_window(
        &self,
        request: &WindowCaptureRequest,
        cancel: &dyn Cancel,
    ) -> PlatformResult<CapturedFrame> {
        // A cancelled request does no work at all
        if cancel.is_cancelled() {
            return Err(PlatformError::Cancelled);
        }
        let window = find_window(&request.window_id)?;
        // Refused instead of silently returning an opaque picture
        if request.transparent {
            return Err(PlatformError::Unsupported("capture.window.transparent"));
        }
        let _coords = PhysicalCoords::enter();
        // The client area leaves the title bar and the borders out
        let rect = if request.client_area_only {
            client_rect(window)?
        } else {
            frame_rect(window)?
        };
        let all = screens()?;
        // Only what lies on the screen has pixels (a minimised window lies far outside)
        let visible = virtual_screen(&all)
            .and_then(|screen| overlap(&rect, &screen))
            .ok_or_else(|| {
                PlatformError::NotFound(format!("window {} is not on screen", request.window_id))
            })?;
        let mut image = grab(&visible)?;
        // The pointer is drawn when asked for
        if request.include_cursor {
            image = with_pointer(&visible, image);
        }
        // SAFETY: a window that closed meanwhile only gives some monitor back
        let home = unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST) };
        Ok(CapturedFrame {
            image,
            bounds: physical(&visible),
            scale_factor: all
                .iter()
                .find(|s| s.handle == home)
                .map_or(1.0, |s| s.info.scale_factor),
        })
    }

    fn capture_own_window(
        &self,
        request: &OwnWindowRequest,
        cancel: &dyn Cancel,
    ) -> PlatformResult<CapturedFrame> {
        // A cancelled request does no work at all
        if cancel.is_cancelled() {
            return Err(PlatformError::Cancelled);
        }
        let _coords = PhysicalCoords::enter();
        // The windows of this process at that place, front to back
        let here: Vec<_> = own_windows()?
            .into_iter()
            .filter(|w| sits_at(&w.rect, w.scale, request.outer))
            .collect();
        // The titled window if there is one, else the front-most
        let window = here
            .iter()
            .find(|w| w.title == request.title)
            .or_else(|| here.first())
            .ok_or_else(|| PlatformError::NotFound(format!("window at {:?}", request.outer)))?;
        let rect = window.rect;
        let picture = MemoryBitmap::new(rect.right - rect.left, rect.bottom - rect.top)?;
        // SAFETY: the window belongs to this process and the context is live
        let printed = unsafe { PrintWindow(window.handle, picture.dc(), RENDER_FULL_CONTENT) };
        // A refusal is reported, never an empty picture
        if !printed.as_bool() {
            return Err(last_error("PrintWindow"));
        }
        Ok(CapturedFrame {
            image: picture.opaque()?,
            bounds: physical(&rect),
            scale_factor: window.scale,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DISPLAY: RECT = RECT {
        left: -1920,
        top: 100,
        right: 0,
        bottom: 1180,
    };

    /// Covers: [L7] a limited grab reads the top-left corner only, and a large limit reads everything
    #[test]
    fn a_limit_cuts_the_top_left_corner() {
        let cut = corner(&DISPLAY, Some(64));
        assert_eq!(
            (cut.left, cut.top, cut.right, cut.bottom),
            (-1920, 100, -1856, 164)
        );
        assert_eq!(corner(&DISPLAY, Some(u32::MAX)), DISPLAY);
        assert_eq!(corner(&DISPLAY, None), DISPLAY);
    }

    /// Covers: [UI-P-2-07] an own window is recognised in points on its own monitor, two points off at most
    #[test]
    fn an_own_window_is_matched_in_points() {
        let rect = RECT {
            left: 150,
            top: 300,
            right: 1350,
            bottom: 1200,
        };
        assert!(sits_at(&rect, 1.5, [100.0, 200.0, 800.0, 600.0]));
        assert!(sits_at(&rect, 1.5, [102.0, 198.0, 800.0, 600.0]));
        assert!(!sits_at(&rect, 1.5, [103.0, 200.0, 800.0, 600.0]));
        // The same pixels on a 100 % monitor are another place
        assert!(!sits_at(&rect, 1.0, [100.0, 200.0, 800.0, 600.0]));
    }
}
