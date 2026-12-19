//! Contract suites of the display, capture, cursor, wallpaper, window and input traits (R5-02, R5-03).
//!
//! Original: none. Ported from: `$TS packages/core/src/testing/contracts/` (capture, windows). Each suite takes the
//! implementation (fake or native) and panics on the first violation, so the fakes and the real OS code agree.
//! Rules that need the OS to be in a particular state (a granted permission) live in the native tests, not here.

use crate::capture::{
    CaptureSupport, CapturedFrame, CursorSource, DisplayCaptureRequest, ScreenCapturer, WallpaperReader,
};
use crate::displays::{DisplayInfo, Displays};
use crate::error::PlatformError;
use crate::input::InputSynthesizer;
use crate::windows::{WindowController, WindowInspector};
use sx_contracts::cancel::{CancelSource, CancelToken};
use sx_contracts::image::ImageFormat;
use sx_geometry::{Physical, Point};

/// Covers: [F-CAP-06] ids unique and non-empty, exactly one primary, positive sizes, a positive scale, the work area
/// inside the bounds, and a change sink that can be set. Returns the list for the capture suites.
pub fn displays(d: &dyn Displays) -> Vec<DisplayInfo> {
    let list = d.list().unwrap();
    // A machine under test has at least one monitor
    assert!(!list.is_empty(), "at least one display");
    // Ids are stable keys, so they must be non-empty and distinct
    let mut ids: Vec<&str> = list.iter().map(|x| x.id.as_str()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), list.len(), "display ids are unique");
    assert!(list.iter().all(|x| !x.id.is_empty()), "display ids are not empty");
    // Exactly one primary monitor
    assert_eq!(
        list.iter().filter(|x| x.is_primary).count(),
        1,
        "exactly one primary display"
    );
    // Every monitor has a real size and scale, and its work area lies inside its bounds
    for x in &list {
        assert!(
            x.bounds.width > 0.0 && x.bounds.height > 0.0,
            "{}: positive bounds",
            x.id
        );
        assert!(x.scale_factor >= 1.0, "{}: scale is at least 1", x.id);
        assert!(!x.name.is_empty(), "{}: has a name", x.id);
        assert!(
            x.work_area.width > 0.0 && x.work_area.height > 0.0,
            "{}: the work area is not empty",
            x.id
        );
        assert_eq!(
            x.work_area.intersect(&x.bounds),
            x.work_area,
            "{}: work area inside bounds",
            x.id
        );
    }
    // Listing twice agrees (the layout does not change by itself)
    assert_eq!(d.list().unwrap(), list, "two lists of an unchanged layout agree");
    // A sink can be installed (and replaced)
    d.set_change_sink(Box::new(|| {})).unwrap();
    d.set_change_sink(Box::new(|| {})).unwrap();
    list
}

/// A frame is a whole picture whose size matches its bounds.
fn check_frame(frame: &CapturedFrame, display: &DisplayInfo) {
    let img = &frame.image;
    // The byte count follows the size
    assert_eq!(
        img.data.len(),
        img.width as usize * img.height as usize * 4,
        "RGBA byte count"
    );
    // Physical bounds and picture are 1:1
    assert_eq!(
        (f64::from(img.width), f64::from(img.height)),
        (frame.bounds.width, frame.bounds.height),
        "{}: frame size equals its physical bounds",
        display.id
    );
    assert_eq!(
        frame.bounds, display.bounds,
        "{}: frame bounds are the display bounds",
        display.id
    );
    assert_eq!(
        frame.scale_factor, display.scale_factor,
        "{}: scale carried",
        display.id
    );
}

/// True when the picture is not one repeated colour.
pub fn is_not_blank(img: &sx_contracts::image::RgbaImage) -> bool {
    let first = img.data.get(0..4);
    // Any pixel that differs from the first one proves the picture has content
    img.data
        .as_chunks::<4>()
        .0
        .iter()
        .any(|px| Some(px.as_slice()) != first)
}

/// Covers: [F-CAP-06] one frame per display with the right size, a subset by id, unknown id `NotFound`, a set cancel
/// token `Cancelled`, and `Displays` is advertised. `list` is the result of [`displays`].
pub fn screen_capturer(c: &dyn ScreenCapturer, list: &[DisplayInfo]) {
    assert!(
        c.supports().contains(&CaptureSupport::Displays),
        "whole displays are supported"
    );
    let live = CancelToken::default();
    // Every display, in list order
    let frames = c
        .capture_displays(&DisplayCaptureRequest::default(), &live)
        .unwrap();
    assert_eq!(frames.len(), list.len(), "one frame per display");
    // Each frame matches the display with its bounds, and is not blank
    for display in list {
        let frame = frames
            .iter()
            .find(|f| f.bounds == display.bounds)
            .unwrap_or_else(|| panic!("a frame for display {}", display.id));
        check_frame(frame, display);
        assert!(
            is_not_blank(&frame.image),
            "{}: the capture is not blank",
            display.id
        );
    }
    // One display by id gives exactly that frame
    let only = &list[0];
    let request = DisplayCaptureRequest {
        display_ids: Some(vec![only.id.clone()]),
        include_cursor: false,
        max_pixels: None,
    };
    let one = c.capture_displays(&request, &live).unwrap();
    assert_eq!(one.len(), 1, "the subset has one frame");
    check_frame(&one[0], only);
    // An unknown id fails the whole call
    let bad = DisplayCaptureRequest {
        display_ids: Some(vec![only.id.clone(), "no-such-display".into()]),
        include_cursor: false,
        max_pixels: None,
    };
    assert!(matches!(
        c.capture_displays(&bad, &live),
        Err(PlatformError::NotFound(_))
    ));
    // An empty id list captures nothing
    let none = DisplayCaptureRequest {
        display_ids: Some(Vec::new()),
        include_cursor: false,
        max_pixels: None,
    };
    assert!(
        c.capture_displays(&none, &live).unwrap().is_empty(),
        "no ids, no frames"
    );
    // A cancelled token stops the call before any capture
    let cancelled = CancelToken::default();
    cancelled.cancel();
    assert_eq!(
        c.capture_displays(&DisplayCaptureRequest::default(), &cancelled)
            .unwrap_err(),
        PlatformError::Cancelled
    );
}

/// Covers: [L7] a request with `max_pixels` gets, per display, a frame of at most that many pixels on a side taken from the display's
/// top-left corner; the frame still names the whole display (bounds, scale), and zero pixels is refused.
pub fn max_pixels_limits_the_frame(c: &dyn ScreenCapturer, list: &[DisplayInfo]) {
    let live = CancelToken::default();
    let small = DisplayCaptureRequest {
        display_ids: None,
        include_cursor: false,
        max_pixels: Some(64),
    };
    let frames = c.capture_displays(&small, &live).unwrap();
    assert_eq!(frames.len(), list.len(), "one frame per display");
    // Each frame is small, whole, and still belongs to its display
    for display in list {
        let frame = frames
            .iter()
            .find(|f| f.bounds == display.bounds)
            .unwrap_or_else(|| panic!("a frame for display {}", display.id));
        let img = &frame.image;
        assert!(
            (1..=64).contains(&img.width) && (1..=64).contains(&img.height),
            "{}: {}x{} is not within 64 pixels",
            display.id,
            img.width,
            img.height
        );
        assert_eq!(
            img.data.len(),
            img.width as usize * img.height as usize * 4,
            "RGBA byte count"
        );
        assert_eq!(
            frame.scale_factor, display.scale_factor,
            "{}: scale carried",
            display.id
        );
    }
    // A limit above the display size changes nothing
    let big = DisplayCaptureRequest {
        display_ids: None,
        include_cursor: false,
        max_pixels: Some(u32::MAX),
    };
    // Every frame is as large as its display
    for frame in c.capture_displays(&big, &live).unwrap() {
        assert_eq!(
            (f64::from(frame.image.width), f64::from(frame.image.height)),
            (frame.bounds.width, frame.bounds.height),
            "a large limit gives the whole display"
        );
    }
    // No pixels at all is a bad request, not an empty picture
    let zero = DisplayCaptureRequest {
        display_ids: None,
        include_cursor: false,
        max_pixels: Some(0),
    };
    assert!(matches!(
        c.capture_displays(&zero, &live),
        Err(PlatformError::Invalid(_))
    ));
}

/// Covers: [F-CAP-14] a snapshot, when present, is a whole picture with a hotspot inside it and a position on a display.
pub fn cursor_source(c: &dyn CursorSource, list: &[DisplayInfo]) {
    // Hidden or unreadable cursor is allowed
    let Some(snap) = c.snapshot().unwrap() else {
        return;
    };
    // The picture is whole
    assert!(
        snap.image.width > 0 && snap.image.height > 0,
        "cursor picture has a size"
    );
    assert_eq!(
        snap.image.data.len(),
        snap.image.width as usize * snap.image.height as usize * 4
    );
    // The scale is real
    assert!(snap.scale_factor >= 1.0, "cursor scale");
    // The hotspot is inside the picture (points, so up to width / scale)
    assert!(
        snap.hotspot.x >= 0.0
            && snap.hotspot.y >= 0.0
            && snap.hotspot.x <= f64::from(snap.image.width)
            && snap.hotspot.y <= f64::from(snap.image.height),
        "hotspot inside the picture"
    );
    // The position lies on one of the displays
    assert!(
        list.iter().any(|d| d.bounds.contains(snap.position)),
        "cursor position on a display"
    );
}

/// Covers: [F-CAP-14] the wallpaper, when there is one, is a non-empty file whose bytes match its format.
pub fn wallpaper_reader(w: &dyn WallpaperReader) {
    // No wallpaper is a valid answer
    let Some(found) = w.read().unwrap() else {
        return;
    };
    let bytes = &found.image.bytes;
    assert!(!bytes.is_empty(), "wallpaper bytes");
    // The declared format agrees with the magic bytes
    match found.image.format {
        ImageFormat::Png => assert!(bytes.starts_with(&[0x89, b'P', b'N', b'G']), "PNG signature"),
        ImageFormat::Jpeg => assert!(bytes.starts_with(&[0xFF, 0xD8]), "JPEG signature"),
        ImageFormat::Gif => assert!(bytes.starts_with(b"GIF8"), "GIF signature"),
        ImageFormat::Bmp => assert!(bytes.starts_with(b"BM"), "BMP signature"),
    }
}

/// Covers: [F-CAP-19] window ids unique, sizes positive, a title and process name are text, `describe` of an unknown id
/// is `NotFound` or `Unsupported`, and the active window (if any) is a well-formed window.
pub fn window_inspector(w: &dyn WindowInspector) {
    let list = w.list_windows(true).unwrap();
    // Ids are keys
    let mut ids: Vec<&str> = list.iter().map(|x| x.id.as_str()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), list.len(), "window ids are unique");
    // Every window has an id and a real rectangle
    for win in &list {
        assert!(!win.id.is_empty(), "window id is not empty");
        assert!(
            win.bounds.width > 0.0 && win.bounds.height > 0.0,
            "window {} has a size",
            win.id
        );
    }
    // Without children the list is a subset of the full one
    let top = w.list_windows(false).unwrap();
    assert!(top.len() <= list.len(), "top-level windows are a subset");
    assert!(
        top.iter().all(|t| list.iter().any(|l| l.id == t.id)),
        "top-level ids are in the full list"
    );
    // The active window, when there is one, has an id and a size too
    if let Some(active) = w.active_window().unwrap() {
        assert!(
            !active.id.is_empty() && active.bounds.width > 0.0,
            "active window is well formed"
        );
    }
    // An unknown id is refused, or the OS reports no extra rows at all
    assert!(
        matches!(
            w.describe("no-such-window"),
            Err(PlatformError::NotFound(_) | PlatformError::Unsupported(_))
        ),
        "describe of an unknown window"
    );
    // The fullscreen probe answers or says it cannot
    assert!(matches!(
        w.is_fullscreen_active(),
        Ok(_) | Err(PlatformError::Unsupported(_))
    ));
}

/// Covers: [F-CAP-09] opacity outside 10..=100 is `Invalid` before anything else, and an unknown window is `NotFound`
/// or the operation is `Unsupported`.
pub fn window_controller(c: &dyn WindowController) {
    // Out-of-range opacity is rejected whatever the window is
    for bad in [0u8, 9, 101, 255] {
        assert!(
            matches!(
                c.set_opacity("no-such-window", bad),
                Err(PlatformError::Invalid(_))
            ),
            "opacity {bad} is invalid"
        );
    }
    // A valid opacity on an unknown window is NotFound (or unsupported on this OS)
    assert!(matches!(
        c.set_opacity("no-such-window", 50),
        Err(PlatformError::NotFound(_) | PlatformError::Unsupported(_))
    ));
    assert!(matches!(
        c.set_top_most("no-such-window", true),
        Err(PlatformError::NotFound(_) | PlatformError::Unsupported(_))
    ));
    assert!(matches!(
        c.set_borderless("no-such-window", true),
        Err(PlatformError::NotFound(_) | PlatformError::Unsupported(_))
    ));
}

/// Covers: [F-SCR-03] an empty accelerator and a zero scroll are `Invalid` without sending anything.
pub fn input_synthesizer_rejects_bad_input(i: &dyn InputSynthesizer, at: Point<Physical>) {
    // Empty and blank accelerators never reach the OS
    for bad in ["", "   "] {
        assert!(
            matches!(i.key(bad), Err(PlatformError::Invalid(_))),
            "key({bad:?}) is invalid"
        );
    }
    // A scroll by nothing is a caller bug, not a no-op
    assert!(matches!(i.scroll(at, 0), Err(PlatformError::Invalid(_))));
}

/// A point on the first display, for the input suites.
pub fn center_of(d: &DisplayInfo) -> Point<Physical> {
    Point::new(
        d.bounds.x + d.bounds.width / 2.0,
        d.bounds.y + d.bounds.height / 2.0,
    )
}
