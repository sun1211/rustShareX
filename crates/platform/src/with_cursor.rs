//! Adds the cursor to any [`ScreenCapturer`] that cannot draw it itself (capability [`CaptureSupport::Cursor`]). The
//! cursor is read at the same moment as the screen and drawn here, so every platform shares one placement rule.
//!
//! Original: `CursorData.DrawCursor` after `Screenshot.CaptureRectangle`.
//! Ported from: `$TS features/capture/with-cursor.ts` and `features/imaging/cursor.ts`.

use crate::capture::{
    CaptureSupport, CapturedFrame, CursorSnapshot, CursorSource, DisplayCaptureRequest, OwnWindowRequest,
    ScreenCapturer, WindowCaptureRequest,
};
use crate::error::PlatformResult;
use std::sync::Arc;
use sx_contracts::cancel::Cancel;
use sx_contracts::image::RgbaImage;

/// JS `Math.round`: halves go toward +infinity.
fn round_half_up(v: f64) -> i64 {
    (v + 0.5).floor() as i64
}

/// Physical top-left corner of the cursor picture in virtual-screen pixels.
pub fn cursor_origin(cursor: &CursorSnapshot) -> (i64, i64) {
    // The hotspot is in points; on a 2x display it sits twice as far from the picture's corner in pixels
    (
        round_half_up(cursor.position.x - cursor.hotspot.x * cursor.scale_factor),
        round_half_up(cursor.position.y - cursor.hotspot.y * cursor.scale_factor),
    )
}

/// A copy of `image` (covering `bounds` of the virtual screen, physical pixels) with the cursor drawn on top (straight
/// alpha, source over); the same image when the cursor picture lies entirely outside it.
pub fn draw_cursor(image: &RgbaImage, bounds_origin: (i64, i64), cursor: &CursorSnapshot) -> RgbaImage {
    // 1. Where the cursor picture lands inside the image
    let origin = cursor_origin(cursor);
    let (left, top) = (origin.0 - bounds_origin.0, origin.1 - bounds_origin.1);
    let src = &cursor.image;
    // 2. Clip the cursor to the image; nothing overlaps means nothing to draw
    let x0 = left.max(0);
    let y0 = top.max(0);
    let x1 = i64::from(image.width).min(left + i64::from(src.width));
    let y1 = i64::from(image.height).min(top + i64::from(src.height));
    // The cursor is outside this picture (another display, or outside a region)
    if x1 <= x0 || y1 <= y0 {
        return image.clone();
    }
    let mut data = image.data.to_vec();
    // 3. Blend row by row over the overlapping part
    for y in y0..y1 {
        // Each target pixel takes the cursor pixel at the same offset from the cursor's corner
        for x in x0..x1 {
            let s = (((y - top) * i64::from(src.width) + (x - left)) * 4) as usize;
            let d = ((y * i64::from(image.width) + x) * 4) as usize;
            // Both slices exist for well-formed images
            let (Some(sp), Some(dp)) = (src.data.get(s..s + 4), data.get_mut(d..d + 4)) else {
                // A malformed buffer: skip the pixel rather than panic
                continue;
            };
            let sa = f64::from(sp[3]) / 255.0;
            // Fully transparent cursor pixels leave the capture untouched
            if sa == 0.0 {
                continue;
            }
            let da = f64::from(dp[3]) / 255.0;
            // out_a = sa + da(1 - sa); each colour is weighted by its alpha and divided by out_a
            let out_a = sa + da * (1.0 - sa);
            // Every colour channel uses the same weights
            for c in 0..3 {
                let mixed = (f64::from(sp[c]) * sa + f64::from(dp[c]) * da * (1.0 - sa)) / out_a;
                dp[c] = mixed.round().clamp(0.0, 255.0) as u8;
            }
            dp[3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
    RgbaImage {
        width: image.width,
        height: image.height,
        data: Arc::from(data),
    }
}

/// A frame with the cursor drawn in.
fn paint(frame: CapturedFrame, cursor: Option<&CursorSnapshot>) -> CapturedFrame {
    // No cursor to draw
    let Some(cursor) = cursor else {
        return frame;
    };
    let origin = (round_half_up(frame.bounds.x), round_half_up(frame.bounds.y));
    CapturedFrame {
        image: draw_cursor(&frame.image, origin, cursor),
        ..frame
    }
}

/// A capturer that draws the cursor into what its inner capturer returns.
pub struct WithCursor {
    inner: Arc<dyn ScreenCapturer>,
    cursor: Arc<dyn CursorSource>,
}

/// Wraps `capturer`; one that already draws the cursor itself is returned as it is, so it is never drawn twice.
pub fn with_cursor(
    capturer: Arc<dyn ScreenCapturer>,
    cursor: Arc<dyn CursorSource>,
) -> Arc<dyn ScreenCapturer> {
    // A native cursor drawer stays as it is
    if capturer.supports().contains(&CaptureSupport::Cursor) {
        return capturer;
    }
    Arc::new(WithCursor {
        inner: capturer,
        cursor,
    })
}

impl WithCursor {
    /// The cursor when asked for; a failed read never fails the capture (it only loses the cursor).
    fn read(&self, wanted: bool) -> Option<CursorSnapshot> {
        // ShowCursor is off: no read at all
        if !wanted {
            return None;
        }
        // The helper may be gone or slow: the picture is more important than the cursor
        self.cursor.snapshot().ok().flatten()
    }
}

impl ScreenCapturer for WithCursor {
    fn supports(&self) -> Vec<CaptureSupport> {
        let mut all = self.inner.supports();
        // Claims the cursor support once
        if !all.contains(&CaptureSupport::Cursor) {
            all.push(CaptureSupport::Cursor);
        }
        all
    }

    fn capture_displays(
        &self,
        request: &DisplayCaptureRequest,
        cancel: &dyn Cancel,
    ) -> PlatformResult<Vec<CapturedFrame>> {
        // Screen and cursor are read back to back, so the cursor matches the moment of the grab
        // A frame cut to a corner has no pointer painted into it
        let snapshot = self.read(request.include_cursor && request.max_pixels.is_none());
        let frames = self.inner.capture_displays(request, cancel)?;
        Ok(frames.into_iter().map(|f| paint(f, snapshot.as_ref())).collect())
    }

    fn capture_window(
        &self,
        request: &WindowCaptureRequest,
        cancel: &dyn Cancel,
    ) -> PlatformResult<CapturedFrame> {
        let snapshot = self.read(request.include_cursor);
        Ok(paint(
            self.inner.capture_window(request, cancel)?,
            snapshot.as_ref(),
        ))
    }

    fn capture_own_window(
        &self,
        request: &OwnWindowRequest,
        cancel: &dyn Cancel,
    ) -> PlatformResult<CapturedFrame> {
        // A window's own pixels have no pointer over them: the inner capturer's answer is passed on as it is
        self.inner.capture_own_window(request, cancel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::PlatformError;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use sx_contracts::cancel::CancelToken;
    use sx_geometry::{Point, Rect};

    /// A solid image of one colour.
    fn solid(width: u32, height: u32, rgba: [u8; 4]) -> RgbaImage {
        let data: Vec<u8> = (0..width * height).flat_map(|_| rgba).collect();
        RgbaImage {
            width,
            height,
            data: Arc::from(data),
        }
    }

    fn pixel(image: &RgbaImage, x: u32, y: u32) -> [u8; 4] {
        let at = ((y * image.width + x) * 4) as usize;
        [
            image.data[at],
            image.data[at + 1],
            image.data[at + 2],
            image.data[at + 3],
        ]
    }

    /// A cursor of `points` x `points` points at `scale`: an opaque red picture with its hotspot at (1, 1) points.
    fn cursor_at(x: f64, y: f64, scale: u32) -> CursorSnapshot {
        CursorSnapshot {
            image: solid(2 * scale, 2 * scale, [255, 0, 0, 255]),
            hotspot: Point::new(1.0, 1.0),
            position: Point::new(x, y),
            scale_factor: f64::from(scale),
        }
    }

    const BLUE: [u8; 4] = [0, 0, 255, 255];
    const RED: [u8; 4] = [255, 0, 0, 255];
    const BLACK: [u8; 4] = [0, 0, 0, 255];

    /// Covers: [F-CAP-14], [F-RGN-02]
    // Ported: cursor.test.ts "1x: the picture's corner is the position minus the hotspot"
    #[test]
    fn at_1x_the_corner_is_the_position_minus_the_hotspot() {
        // Scenario: hotspot (1,1) pt at physical (10,10) on a 1x display: corner (9,9), 2x2 pixels
        let cursor = cursor_at(10.0, 10.0, 1);
        assert_eq!(cursor_origin(&cursor), (9, 9));
        let out = draw_cursor(&solid(20, 20, BLUE), (0, 0), &cursor);
        // Inside the 2x2 square red, just outside it still blue
        assert_eq!(
            [
                pixel(&out, 9, 9),
                pixel(&out, 10, 10),
                pixel(&out, 8, 9),
                pixel(&out, 11, 10)
            ],
            [RED, RED, BLUE, BLUE]
        );
    }

    /// Covers: [F-CAP-14], [F-RGN-02]
    // Ported: cursor.test.ts "Retina 2x: the hotspot is scaled to pixels and the 2x picture keeps its physical size"
    #[test]
    fn at_retina_2x_the_hotspot_is_scaled_to_pixels() {
        // Scenario: hotspot (1,1) pt = (2,2) px at physical (20,20): corner (18,18), a 4x4 pixel square
        let cursor = cursor_at(20.0, 20.0, 2);
        assert_eq!(cursor_origin(&cursor), (18, 18));
        let out = draw_cursor(&solid(40, 40, BLUE), (0, 0), &cursor);
        assert_eq!(
            [
                pixel(&out, 18, 18),
                pixel(&out, 21, 21),
                pixel(&out, 17, 18),
                pixel(&out, 22, 21)
            ],
            [RED, RED, BLUE, BLUE]
        );
    }

    /// Covers: [F-CAP-14], [F-RGN-02]
    // Ported: cursor.test.ts "places by the image's virtual-screen bounds, clips at the edge and skips a miss"
    #[test]
    fn places_by_the_bounds_clips_at_the_edge_and_skips_a_miss() {
        // Scenario: the image covers (100,50)-(110,60); the corner is at (99,49), so only its bottom-right pixel lands
        let image = solid(10, 10, BLUE);
        let out = draw_cursor(&image, (100, 50), &cursor_at(100.0, 50.0, 1));
        assert_eq!(
            [pixel(&out, 0, 0), pixel(&out, 1, 0), pixel(&out, 0, 1)],
            [RED, BLUE, BLUE]
        );
        // The source image is not changed in place
        assert_eq!(pixel(&image, 0, 0), BLUE);
        // A cursor far away returns the same pixels untouched
        let miss = draw_cursor(&image, (100, 50), &cursor_at(0.0, 0.0, 1));
        assert!(Arc::ptr_eq(&miss.data, &image.data) || miss == image);
    }

    /// Covers: [F-CAP-14], [F-RGN-02]
    // Ported: cursor.test.ts "blends straight alpha over the capture and leaves transparent cursor pixels alone"
    #[test]
    fn blends_straight_alpha_and_leaves_transparent_pixels_alone() {
        // Scenario: a half-transparent white pixel over black, and a fully transparent pixel
        let cursor = CursorSnapshot {
            image: RgbaImage {
                width: 2,
                height: 1,
                data: Arc::from(vec![255, 255, 255, 128, 255, 0, 0, 0]),
            },
            hotspot: Point::new(0.0, 0.0),
            position: Point::new(0.0, 0.0),
            scale_factor: 1.0,
        };
        let out = draw_cursor(&solid(2, 1, BLACK), (0, 0), &cursor);
        // 255 x 128/255 = 128 on an opaque background; the transparent one keeps black
        assert_eq!(
            [pixel(&out, 0, 0), pixel(&out, 1, 0)],
            [[128, 128, 128, 255], BLACK]
        );
    }

    /// A capturer over one black 10x10 display at (0,0).
    struct Base(Vec<CaptureSupport>);

    fn frame() -> CapturedFrame {
        CapturedFrame {
            image: solid(10, 10, BLACK),
            bounds: Rect::new(0.0, 0.0, 10.0, 10.0),
            scale_factor: 1.0,
        }
    }

    impl ScreenCapturer for Base {
        fn supports(&self) -> Vec<CaptureSupport> {
            self.0.clone()
        }
        fn capture_displays(
            &self,
            _: &DisplayCaptureRequest,
            _: &dyn Cancel,
        ) -> PlatformResult<Vec<CapturedFrame>> {
            Ok(vec![frame()])
        }
        fn capture_window(&self, _: &WindowCaptureRequest, _: &dyn Cancel) -> PlatformResult<CapturedFrame> {
            Ok(frame())
        }
    }

    /// A cursor source that counts its reads.
    struct Reads(AtomicUsize, PlatformResult<Option<CursorSnapshot>>);

    impl CursorSource for Reads {
        fn snapshot(&self) -> PlatformResult<Option<CursorSnapshot>> {
            self.0.fetch_add(1, Ordering::SeqCst);
            self.1.clone()
        }
    }

    fn base() -> Arc<dyn ScreenCapturer> {
        Arc::new(Base(vec![CaptureSupport::Displays, CaptureSupport::Window]))
    }

    /// Covers: [F-CAP-14]
    // Ported: cursor.test.ts "draws the cursor only when ShowCursor asks for it, on displays and windows, ..."
    #[test]
    fn draws_the_cursor_only_when_asked_on_displays_and_windows_and_claims_support() {
        // Scenario: the source counts its reads
        let source = Arc::new(Reads(AtomicUsize::new(0), Ok(Some(cursor_at(5.0, 5.0, 1)))));
        let capturer = with_cursor(base(), source.clone());
        assert!(capturer.supports().contains(&CaptureSupport::Cursor));
        let cancel = CancelToken::default();
        let plain = capturer.capture_displays(
            &DisplayCaptureRequest {
                display_ids: None,
                include_cursor: false,
                max_pixels: None,
            },
            &cancel,
        );
        let shown = capturer.capture_displays(
            &DisplayCaptureRequest {
                display_ids: None,
                include_cursor: true,
                max_pixels: None,
            },
            &cancel,
        );
        let window = capturer.capture_window(
            &WindowCaptureRequest {
                window_id: "1".into(),
                include_cursor: true,
                ..WindowCaptureRequest::default()
            },
            &cancel,
        );
        // 1. Off: no read and black pixels; 2. on: red at the hotspot for displays and windows
        let at = |image: &RgbaImage| pixel(image, 5, 5);
        assert_eq!(source.0.load(Ordering::SeqCst), 2);
        assert_eq!(at(&plain.unwrap_or_default()[0].image), BLACK);
        assert_eq!(at(&shown.unwrap_or_default()[0].image), RED);
        assert_eq!(
            at(&window.map(|f| f.image).unwrap_or_else(|_| solid(10, 10, BLACK))),
            RED
        );
    }

    /// Covers: [F-CAP-14]
    // Ported: cursor.test.ts "a failed or empty cursor read keeps the capture; a capturer that draws the cursor itself ..."
    #[test]
    fn a_failed_or_empty_read_keeps_the_capture_and_a_native_drawer_is_not_wrapped() {
        // Scenario: the helper fails, then answers "no cursor"
        let cancel = CancelToken::default();
        let request = DisplayCaptureRequest {
            display_ids: None,
            include_cursor: true,
            max_pixels: None,
        };
        let failing = with_cursor(
            base(),
            Arc::new(Reads(
                AtomicUsize::new(0),
                Err(PlatformError::Unsupported("gone")),
            )),
        );
        assert_eq!(
            pixel(
                &failing.capture_displays(&request, &cancel).unwrap_or_default()[0].image,
                5,
                5
            ),
            BLACK
        );
        let hidden = with_cursor(base(), Arc::new(Reads(AtomicUsize::new(0), Ok(None))));
        assert_eq!(
            pixel(
                &hidden.capture_displays(&request, &cancel).unwrap_or_default()[0].image,
                5,
                5
            ),
            BLACK
        );
        // A native cursor drawer stays as it is, so the cursor is never drawn twice
        let native: Arc<dyn ScreenCapturer> =
            Arc::new(Base(vec![CaptureSupport::Displays, CaptureSupport::Cursor]));
        let wrapped = with_cursor(native.clone(), Arc::new(Reads(AtomicUsize::new(0), Ok(None))));
        assert!(Arc::ptr_eq(&native, &wrapped));
    }
}
