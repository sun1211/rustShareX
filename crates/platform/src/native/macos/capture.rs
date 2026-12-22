//! `ScreenCapturer` on macOS: CoreGraphics display grabs, region grabs and window crops (R5-02, ADR 0008).
//!
//! Original: `Screenshot.CaptureRectangle` (GDI `BitBlt` of the virtual screen). Ported from `$TS adapters/capture.ts`.
//! ADR 0008: `CGDisplayCreateImage` is the primary backend (deprecated by Apple but still the only call that needs no
//! entitlement beyond Screen Recording); ScreenCaptureKit is the fallback once the app is bundled (R5-08).

use super::MacPlatform;
use super::permissions::screen_recording_granted;
use super::support::{Screen, cg_image_to_rgba, screens};
use super::windows::own_window_number;
use crate::capture::{
    CaptureSupport, CapturedFrame, CursorSource, DisplayCaptureRequest, OwnWindowRequest, ScreenCapturer,
    WindowCaptureRequest,
};
use crate::error::{PlatformError, PlatformResult};
use crate::native::frame;
use crate::windows::WindowInspector;
use objc2_core_foundation::{CFRetained, CFString, CGPoint, CGRect, CGSize};
// ADR 0008: the deprecated grabs are the documented primary backend
#[allow(deprecated)]
use objc2_core_graphics::{
    CGBitmapContextCreate, CGBitmapContextCreateImage, CGColorSpace, CGContext, CGDisplayCreateImage,
    CGDisplayCreateImageForRect, CGImage, CGImageAlphaInfo, CGWindowImageOption, CGWindowListCreateImage,
    CGWindowListOption, kCGColorSpaceSRGB,
};
use sx_contracts::cancel::Cancel;
use sx_contracts::image::RgbaImage;
use sx_geometry::{Physical, Rect};

/// The picture redrawn into sRGB. A grab comes in the colour space of the display (a calibrated or wide-gamut monitor),
/// whose numbers differ from the colours the app drew: a theme colour would read a few levels off.
fn to_srgb(image: &CGImage) -> PlatformResult<CFRetained<CGImage>> {
    // SAFETY: the constant is a CFString that lives as long as the process
    redraw_in(image, unsafe { kCGColorSpaceSRGB })
}

/// The picture converted into the colour space called `name`, 8 bits per channel with its transparency.
fn redraw_in(image: &CGImage, name: &CFString) -> PlatformResult<CFRetained<CGImage>> {
    let failed = || PlatformError::Io("the picture could not be converted to another colour space".into());
    let (w, h) = (CGImage::width(Some(image)), CGImage::height(Some(image)));
    let space = CGColorSpace::with_name(Some(name)).ok_or_else(failed)?;
    // SAFETY: a null data pointer lets CoreGraphics own the pixels; 0 bytes per row lets it choose the row length
    let context = unsafe {
        CGBitmapContextCreate(
            std::ptr::null_mut(),
            w,
            h,
            8,
            0,
            Some(&space),
            CGImageAlphaInfo::PremultipliedLast.0,
        )
    }
    .ok_or_else(failed)?;
    let whole = CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(w as f64, h as f64));
    // Drawing converts from the picture's own colour space into the context's
    CGContext::draw_image(Some(&context), whole, Some(image));
    CGBitmapContextCreateImage(Some(&context)).ok_or_else(failed)
}

/// The top-left corner of a display, at most `limit` pixels on a side: the OS is asked for that rectangle only, so no
/// whole-display picture is made.
fn grab_corner(screen: &Screen, limit: u32) -> PlatformResult<RgbaImage> {
    let scale = screen.info.scale_factor;
    // The corner in pixels, then in the display's own points, which is what the OS call takes
    let width = screen.info.bounds.width.min(f64::from(limit));
    let height = screen.info.bounds.height.min(f64::from(limit));
    let local = CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(width / scale, height / scale));
    #[allow(deprecated)]
    let image = CGDisplayCreateImageForRect(screen.cg_id, local).ok_or_else(|| {
        PlatformError::Io(format!(
            "CGDisplayCreateImageForRect returned nothing for display {}",
            screen.cg_id
        ))
    })?;
    let rgba = cg_image_to_rgba(&image, true)?;
    // The OS may round the rectangle up by a pixel: the frame is cut back to the limit
    if rgba.width > limit || rgba.height > limit {
        return frame::crop(&rgba, 0, 0, rgba.width.min(limit), rgba.height.min(limit))
            .ok_or_else(|| PlatformError::Io("the corner could not be cropped".into()));
    }
    Ok(rgba)
}

/// Fails with `Permission` unless Screen Recording is granted (a grab without it returns wallpaper only).
fn require_screen_recording() -> PlatformResult<()> {
    // Without the grant macOS silently returns an image without other apps' windows, which would look like a capture
    if screen_recording_granted() {
        return Ok(());
    }
    Err(PlatformError::Permission("screen recording".into()))
}

/// One whole display as an opaque RGBA frame.
fn grab_display(screen: &Screen) -> PlatformResult<RgbaImage> {
    // ADR 0008: the deprecated call is the documented primary backend
    #[allow(deprecated)]
    let image = CGDisplayCreateImage(screen.cg_id).ok_or_else(|| {
        PlatformError::Io(format!(
            "CGDisplayCreateImage returned nothing for display {}",
            screen.cg_id
        ))
    })?;
    let rgba = cg_image_to_rgba(&image, true)?;
    let expected = (screen.info.bounds.width, screen.info.bounds.height);
    // The frame must have exactly the pixel size the layout promised
    if f64::from(rgba.width) != expected.0 || f64::from(rgba.height) != expected.1 {
        return Err(PlatformError::Io(format!(
            "display {} grabbed {}x{} but its bounds are {}x{}",
            screen.cg_id, rgba.width, rgba.height, expected.0, expected.1
        )));
    }
    Ok(rgba)
}

/// Draws the cursor into a frame that covers `bounds` when the pointer is over it.
fn with_cursor(bounds: Rect<Physical>, image: RgbaImage) -> RgbaImage {
    // No cursor information (hidden, or the OS refused): the frame stays as grabbed
    // Hidden cursor or OS refusal: the frame stays as grabbed
    let Ok(Some(cursor)) = MacPlatform.snapshot() else {
        // Nothing to draw
        return image;
    };
    // The picture is clipped by the blend, so only a pointer far outside the frame is skipped
    let margin = 256.0;
    // Pointer far from the frame
    if cursor.position.x < bounds.x - margin
        || cursor.position.y < bounds.y - margin
        || cursor.position.x > bounds.right() + margin
        || cursor.position.y > bounds.bottom() + margin
    {
        // The cursor cannot touch the frame
        return image;
    }
    // Frame-local position of the image's top-left corner: pointer minus hotspot (points scaled to pixels)
    let left = cursor.position.x - bounds.x - cursor.hotspot.x * cursor.scale_factor;
    let top = cursor.position.y - bounds.y - cursor.hotspot.y * cursor.scale_factor;
    frame::blend_over(&image, &cursor.image, left.round() as i64, top.round() as i64)
}

impl MacPlatform {
    /// Captures a physical rectangle that lies on one display. `Invalid` for an empty, non-finite or multi-display
    /// rectangle, `NotFound` when it is on no display, `Permission` without Screen Recording. A rectangle that hangs
    /// over the edge of its display is clipped to it.
    pub fn capture_region(&self, region: Rect<Physical>) -> PlatformResult<CapturedFrame> {
        let finite = [region.x, region.y, region.width, region.height]
            .iter()
            .all(|v| v.is_finite());
        // NaN, infinity, zero and negative sizes have no pixels
        if !finite || region.width <= 0.0 || region.height <= 0.0 {
            return Err(PlatformError::Invalid(
                "the capture region must have a positive size".into(),
            ));
        }
        let all = screens()?;
        // Every display the rectangle overlaps, with the overlap
        let hits: Vec<(&Screen, Rect<Physical>)> = all
            .iter()
            .filter_map(|s| {
                let overlap = region.intersect(&s.info.bounds);
                // Disjoint rectangles overlap nothing
                if overlap.is_empty() {
                    None
                } else {
                    Some((s, overlap))
                }
            })
            .collect();
        // One display: use it; none: off screen; several: ambiguous
        let (screen, overlap) = match hits.as_slice() {
            // Overlaps no display
            [] => return Err(PlatformError::NotFound("the region is on no display".into())),
            [one] => *one,
            // One capture call is one display: a spanning region is the caller's to split (see `capture_displays`)
            _ => return Err(PlatformError::Invalid("the region spans several displays".into())),
        };
        require_screen_recording()?;
        // Display-local pixel rectangle of the overlap
        let px = (overlap.x - screen.info.bounds.x, overlap.y - screen.info.bounds.y);
        let s = screen.info.scale_factor;
        // The rectangle in the display's own points, which is what the OS call takes
        let local = CGRect::new(
            CGPoint::new(px.0 / s, px.1 / s),
            CGSize::new(overlap.width / s, overlap.height / s),
        );
        #[allow(deprecated)]
        let direct = CGDisplayCreateImageForRect(screen.cg_id, local)
            .and_then(|img| cg_image_to_rgba(&img, true).ok())
            .filter(|img| f64::from(img.width) == overlap.width && f64::from(img.height) == overlap.height);
        // Exact-size direct grab, or the whole-display fallback
        let image = match direct {
            Some(img) => img,
            // The OS rounded the rectangle differently: take the whole display and cut the exact pixels out of it
            None => {
                let full = grab_display(screen)?;
                frame::crop(
                    &full,
                    px.0 as u32,
                    px.1 as u32,
                    overlap.width as u32,
                    overlap.height as u32,
                )
                .ok_or_else(|| PlatformError::Io("the region could not be cropped".into()))?
            }
        };
        Ok(CapturedFrame {
            image,
            bounds: overlap,
            scale_factor: s,
        })
    }
}

impl ScreenCapturer for MacPlatform {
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
        let all = screens()?;
        // Which displays: all of them, or the requested ids (an unknown id fails before any pixel is read)
        let wanted: Vec<&Screen> = match &request.display_ids {
            None => all.iter().collect(),
            Some(ids) => {
                let mut picked = Vec::new();
                // Keep the order of the request
                for id in ids {
                    let found = all
                        .iter()
                        .find(|s| &s.info.id == id)
                        .ok_or_else(|| PlatformError::NotFound(format!("display {id}")))?;
                    picked.push(found);
                }
                picked
            }
        };
        require_screen_recording()?;
        let mut frames = Vec::new();
        // One frame per display
        for screen in wanted {
            // Cancelling between displays stops the remaining grabs
            if cancel.is_cancelled() {
                return Err(PlatformError::Cancelled);
            }
            // A limited request asks the OS for the corner only; otherwise the whole display
            let mut image = match request.max_pixels {
                Some(limit) => grab_corner(screen, limit)?,
                None => grab_display(screen)?,
            };
            // The pointer is not part of the screen grab, so it is drawn when asked for (not into a cut corner)
            if request.include_cursor && request.max_pixels.is_none() {
                image = with_cursor(screen.info.bounds, image);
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
        let windows = self.list_windows(false)?;
        let window = windows
            .iter()
            .find(|w| w.id == request.window_id)
            .ok_or_else(|| PlatformError::NotFound(format!("window {}", request.window_id)))?;
        // Transparent backgrounds and client-area crops need per-window capture (ScreenCaptureKit, R5-08)
        if request.transparent {
            return Err(PlatformError::Unsupported("capture.window.transparent"));
        }
        // The window list has no client rectangle either
        if request.client_area_only {
            // Refused instead of silently returning the full window
            return Err(PlatformError::Unsupported("capture.window.client-area"));
        }
        let all = screens()?;
        let centre = window.bounds;
        // The display that holds the window's centre supplies the pixels
        let home = all
            .iter()
            .find(|s| {
                s.info.bounds.contains(sx_geometry::Point::new(
                    centre.x + centre.width / 2.0,
                    centre.y + centre.height / 2.0,
                ))
            })
            .or_else(|| all.iter().find(|s| s.info.is_primary))
            .ok_or_else(|| PlatformError::NotFound("no display".into()))?;
        let visible = window.bounds.intersect(&home.info.bounds);
        let mut frame = self.capture_region(visible)?;
        // The window picture is the screen content in its rectangle (overlapping windows show: ADR 0008 limitation)
        if request.include_cursor {
            frame.image = with_cursor(frame.bounds, frame.image);
        }
        Ok(frame)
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
        // The window server's number of our window at that place: unknown means it is not on screen
        let number = own_window_number(&request.title, request.outer)?.ok_or_else(|| {
            PlatformError::NotFound(format!("window {:?} at {:?}", request.title, request.outer))
        })?;
        // CGRectNull (infinite origin, no size) asks for the window's own bounds, whatever is around it
        let own_bounds = CGRect::new(CGPoint::new(f64::INFINITY, f64::INFINITY), CGSize::new(0.0, 0.0));
        // ADR 0008: the deprecated call is the documented backend. IncludingWindow = this window and no other; IgnoreFraming =
        // without the drop shadow, so the picture is the window's rectangle; the backing resolution is kept (no flag)
        #[allow(deprecated)]
        let image = CGWindowListCreateImage(
            own_bounds,
            CGWindowListOption::OptionIncludingWindow,
            number,
            CGWindowImageOption::BoundsIgnoreFraming,
        )
        .ok_or_else(|| {
            PlatformError::Io(format!(
                "CGWindowListCreateImage returned nothing for window {number}"
            ))
        })?;
        // Straight alpha: a see-through window (the ruler) keeps its transparent parts
        let srgb = to_srgb(&image)?;
        let rgba = cg_image_to_rgba(&srgb, false)?;
        // Pixels per point of this window: the picture's width over the window's width in points
        let scale = f64::from(rgba.width) / request.outer[2].max(1.0);
        Ok(CapturedFrame {
            bounds: Rect::new(
                request.outer[0] * scale,
                request.outer[1] * scale,
                f64::from(rgba.width),
                f64::from(rgba.height),
            ),
            image: rgba,
            scale_factor: scale,
        })
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;
    use objc2_core_graphics::{
        CGBitmapInfo, CGColorRenderingIntent, CGDataProvider, CGImageByteOrderInfo, kCGColorSpaceDisplayP3,
    };
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use sx_contracts::cancel::CancelToken;

    /// An allocator that counts the live bytes of the one thread that switched counting on (row K-01). The other tests of this
    /// binary run on other threads and are not counted.
    struct CountingAllocator;

    thread_local! {
        /// Whether this thread's allocations are counted; the initial value is a constant, so reading it never allocates.
        static COUNTING: Cell<bool> = const { Cell::new(false) };
    }

    /// Live bytes of the counted thread since counting started.
    static LIVE: AtomicUsize = AtomicUsize::new(0);
    /// The highest value `LIVE` reached.
    static PEAK: AtomicUsize = AtomicUsize::new(0);

    /// Whether the calling thread is the counted one (false while a thread shuts down).
    fn counted() -> bool {
        COUNTING.try_with(Cell::get).unwrap_or(false)
    }

    /// Adds `size` live bytes and keeps the peak.
    fn grew(size: usize) {
        let live = LIVE.fetch_add(size, Ordering::SeqCst) + size;
        PEAK.fetch_max(live, Ordering::SeqCst);
    }

    /// Removes `size` live bytes (a block allocated before counting started must not make the count negative).
    fn shrank(size: usize) {
        let _ = LIVE.try_update(Ordering::SeqCst, Ordering::SeqCst, |live| {
            Some(live.saturating_sub(size))
        });
    }

    // SAFETY: every call is forwarded to `System`, which upholds the contract; the counters are atomics
    unsafe impl GlobalAlloc for CountingAllocator {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            // SAFETY: the layout is the caller's, passed on unchanged
            let ptr = unsafe { System.alloc(layout) };
            // Only a successful allocation of the counted thread counts
            if !ptr.is_null() && counted() {
                grew(layout.size());
            }
            ptr
        }

        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            // The counted thread gives the bytes back
            if counted() {
                shrank(layout.size());
            }
            // SAFETY: `ptr` and `layout` are the pair the caller got from this allocator
            unsafe { System.dealloc(ptr, layout) };
        }

        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
            // SAFETY: `ptr`, `layout` and `new_size` are the caller's, passed on unchanged
            let moved = unsafe { System.realloc(ptr, layout, new_size) };
            // The block changed size: the old bytes go, the new ones come
            if !moved.is_null() && counted() {
                shrank(layout.size());
                grew(new_size);
            }
            moved
        }
    }

    #[global_allocator]
    static ALLOCATOR: CountingAllocator = CountingAllocator;

    /// Starts counting the allocations of the calling thread from zero.
    fn start_counting() {
        LIVE.store(0, Ordering::SeqCst);
        PEAK.store(0, Ordering::SeqCst);
        COUNTING.with(|on| on.set(true));
    }

    /// Stops counting and returns the highest number of live bytes since `start_counting`.
    fn stop_counting() -> usize {
        COUNTING.with(|on| on.set(false));
        PEAK.load(Ordering::SeqCst)
    }

    /// A `width` x `height` picture of one colour, in the layout of a screen grab of this machine.
    fn solid_picture(width: usize, height: usize) -> CFRetained<CGImage> {
        // The buffer belongs to the test and is made before counting starts; the image is a copy of it
        let mut pixels = vec![200_u8; width * height * 4];
        // SAFETY: the constant is a CFString that lives as long as the process
        let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB })).expect("sRGB");
        // SAFETY: the buffer holds `height` rows of `width * 4` bytes and outlives the context; the image is a copy of it
        let context = unsafe {
            CGBitmapContextCreate(
                pixels.as_mut_ptr().cast(),
                width,
                height,
                8,
                width * 4,
                Some(&space),
                CGImageAlphaInfo::PremultipliedLast.0,
            )
        }
        .expect("context");
        CGBitmapContextCreateImage(Some(&context)).expect("picture")
    }

    /// Covers: [REQ-T1b] row K-01: a grab holds one full frame, not three (the OS bytes copied, the converted copy and the
    /// shared copy of it used to be alive together)
    #[test]
    fn a_grab_allocates_one_frame() {
        // One 1080p frame is 8,294,400 bytes
        let (width, height) = (1920, 1080);
        let frame_bytes = width * height * 4;
        let image = solid_picture(width, height);
        start_counting();
        let rgba = cg_image_to_rgba(&image, true).expect("pixels");
        let peak = stop_counting();
        // The result is the whole frame
        assert_eq!(rgba.data.len(), frame_bytes);
        // The peak is the result itself plus a little: before the change it was about three frames
        assert!(
            peak <= frame_bytes + 1024 * 1024,
            "the grab held {peak} bytes at once for a frame of {frame_bytes} bytes"
        );
    }

    /// Covers: [REQ-T1b] row K7-01: a real grab through the public call holds one display-sized frame per display, not three
    /// (the OS bytes copied, the converted copy and the shared copy of it used to be alive together; row K-01 made it one)
    #[test]
    fn a_real_grab_allocates_one_frame_per_display() {
        // Without Screen Recording the call refuses (covered by `every_display_is_captured_at_its_pixel_size`): nothing to count
        if !screen_recording_granted() {
            eprintln!("skipped: Screen Recording is not granted to this process");
            return;
        }
        let all = screens().expect("displays");
        // A runner without a display has nothing to grab
        if all.is_empty() {
            eprintln!("skipped: no display");
            return;
        }
        // One grab per display, each counted on its own
        for screen in &all {
            let request = DisplayCaptureRequest {
                display_ids: Some(vec![screen.info.id.clone()]),
                ..DisplayCaptureRequest::default()
            };
            start_counting();
            let frames = MacPlatform.capture_displays(&request, &CancelToken::default());
            let peak = stop_counting();
            let frames = frames.expect("grab");
            // One frame came back and it is the whole display
            assert_eq!(frames.len(), 1);
            let frame_bytes = frames[0].image.data.len();
            assert_eq!(
                frame_bytes,
                (screen.info.bounds.width * screen.info.bounds.height) as usize * 4
            );
            // The peak is the frame itself plus a little (a second copy would add a whole frame, 8 to 14 MiB)
            assert!(
                peak <= frame_bytes + 1024 * 1024,
                "the grab of display {} held {peak} bytes at once for a frame of {frame_bytes} bytes",
                screen.cg_id
            );
        }
    }

    /// Covers: [REQ-INV2] row K-01: the pixels of a grab are the same as before the change: BGRA source rows with 4 bytes of
    /// padding each become RGBA with alpha 255; the expected bytes are written out by hand from the input
    #[test]
    fn a_grab_has_the_same_pixels_as_before() {
        // 3 x 2 pixels in blue, green, red, skipped order; every row is 12 bytes of pixels + 4 bytes of padding (0xEE)
        static SOURCE: [u8; 32] = [
            10, 20, 30, 0, 11, 21, 31, 0, 12, 22, 32, 0, 0xEE, 0xEE, 0xEE, 0xEE, //
            40, 50, 60, 0, 41, 51, 61, 0, 42, 52, 62, 0, 0xEE, 0xEE, 0xEE, 0xEE,
        ];
        // SAFETY: the constant is a CFString that lives as long as the process
        let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB })).expect("sRGB");
        // SAFETY: the data is a static that lives for the whole process, and no release callback is needed
        let provider = unsafe {
            CGDataProvider::with_data(std::ptr::null_mut(), SOURCE.as_ptr().cast(), SOURCE.len(), None)
        }
        .expect("provider");
        // SAFETY: the provider holds `height * bytes_per_row` bytes; a null `decode` means the default
        let image = unsafe {
            CGImage::new(
                3,
                2,
                8,
                32,
                16,
                Some(&space),
                CGBitmapInfo(CGImageAlphaInfo::NoneSkipFirst.0 | CGImageByteOrderInfo::Order32Little.0),
                Some(&provider),
                std::ptr::null(),
                false,
                CGColorRenderingIntent::RenderingIntentDefault,
            )
        }
        .expect("picture");
        let rgba = cg_image_to_rgba(&image, true).expect("pixels");
        // Red, green, blue and alpha 255 for each pixel, the padding gone
        let expected: [u8; 24] = [
            30, 20, 10, 255, 31, 21, 11, 255, 32, 22, 12, 255, //
            60, 50, 40, 255, 61, 51, 41, 255, 62, 52, 42, 255,
        ];
        assert_eq!((rgba.width, rgba.height), (3, 2));
        assert_eq!(&rgba.data[..], &expected[..]);
    }

    /// A 2 x 2 sRGB picture of one colour.
    fn flat(rgba: [u8; 4]) -> CFRetained<CGImage> {
        let mut pixels = [rgba; 4];
        // SAFETY: the constant is a CFString that lives as long as the process
        let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB })).expect("sRGB");
        // SAFETY: the buffer holds 2 rows of 8 bytes and outlives the context; the image below is a copy of it
        let context = unsafe {
            CGBitmapContextCreate(
                pixels.as_mut_ptr().cast(),
                2,
                2,
                8,
                8,
                Some(&space),
                CGImageAlphaInfo::PremultipliedLast.0,
            )
        }
        .expect("context");
        CGBitmapContextCreateImage(Some(&context)).expect("picture")
    }

    /// Covers: [REQ-INV2] row K-01: a translucent premultiplied pixel (a cursor) becomes straight alpha, the colours divided by
    /// the alpha and rounded; the expected bytes are worked out by hand: 50 * 255 / 100 = 127.5, 25 * 255 / 100 = 63.75
    #[test]
    fn a_translucent_premultiplied_pixel_becomes_straight_alpha() {
        // One pixel in red, green, blue, alpha order, colours already multiplied by the alpha (100 of 255)
        static SOURCE: [u8; 4] = [50, 25, 0, 100];
        // SAFETY: the constant is a CFString that lives as long as the process
        let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB })).expect("sRGB");
        // SAFETY: the data is a static that lives for the whole process, and no release callback is needed
        let provider = unsafe {
            CGDataProvider::with_data(std::ptr::null_mut(), SOURCE.as_ptr().cast(), SOURCE.len(), None)
        }
        .expect("provider");
        // SAFETY: the provider holds `height * bytes_per_row` bytes; a null `decode` means the default
        let image = unsafe {
            CGImage::new(
                1,
                1,
                8,
                32,
                4,
                Some(&space),
                CGBitmapInfo(CGImageAlphaInfo::PremultipliedLast.0),
                Some(&provider),
                std::ptr::null(),
                false,
                CGColorRenderingIntent::RenderingIntentDefault,
            )
        }
        .expect("picture");
        // Not opaque: the alpha is the source's own
        let rgba = cg_image_to_rgba(&image, false).expect("pixels");
        assert_eq!(&rgba.data[..], &[128, 64, 0, 100][..]);
    }

    /// Covers: [UI-P-2-07] a window picture that arrives in the display's colour space reads in the app's own sRGB
    /// colours again
    #[test]
    fn a_picture_in_the_display_colour_space_reads_in_srgb() {
        let accent = [0, 120, 212, 255];
        // SAFETY: the constant is a CFString that lives as long as the process
        let p3 = redraw_in(&flat(accent), unsafe { kCGColorSpaceDisplayP3 }).expect("P3 picture");
        let raw = cg_image_to_rgba(&p3, false).expect("P3 pixels").data[..4].to_vec();
        // The same colour has other numbers on a wide-gamut display
        assert_ne!(raw, accent);
        let back = cg_image_to_rgba(&to_srgb(&p3).expect("sRGB picture"), false).expect("pixels");
        let read = &back.data[..4];
        // Rounding may move a channel by one level on each of the two conversions
        for (got, want) in read.iter().zip(accent) {
            assert!(got.abs_diff(want) <= 2, "{read:?} instead of {accent:?}");
        }
    }
}
