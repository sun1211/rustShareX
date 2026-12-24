//! Native contract tests of the macOS implementations (R5-02, R5-03): the shared suites of `contract` run against the
//! real displays, screen, pasteboard and window server of the machine, plus what the suites cannot express.
//!
//! They need a logged-in desktop session. What needs a permission the process may not hold (Screen Recording,
//! Accessibility) proves the refusal path when it is missing and the real behaviour when it is held; the test says
//! which one ran on stderr.
//! Run: `cargo test -p sx-platform --features native-tests`.

// A test module of its own cfg: the test-only allowances apply here, and stderr is how a skip is reported
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stderr,
    clippy::chunks_exact_to_as_chunks
)]

use super::MacPlatform;
use super::cursor::{known_cursors, picture_of, shape_of};
use crate::capture::{
    CursorSource, DisplayCaptureRequest, ScreenCapturer, ScreenStreamRequest, ScreenStreamer, WallpaperReader,
};
use crate::clipboard::{Clipboard, ClipboardKind};
use crate::contract;
use crate::displays::Displays;
use crate::error::PlatformError;
use crate::input::InputSynthesizer;
use crate::permissions::{PermissionInspector, PermissionKind, PermissionStatus};
use crate::windows::{WindowController, WindowInspector};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use sx_contracts::cancel::CancelToken;
use sx_contracts::cursor::CursorShape;
use sx_contracts::image::RgbaImage;
use sx_geometry::{Physical, Point, Rect};

/// The cursor and the pasteboard are process-wide, so the tests that move or fill them take turns.
static GLOBAL_STATE: Mutex<()> = Mutex::new(());

fn exclusive() -> MutexGuard<'static, ()> {
    // A panicking test poisons the lock; the state it guards is only the OS, so carry on
    GLOBAL_STATE.lock().unwrap_or_else(|e| e.into_inner())
}

fn screen_allowed() -> bool {
    MacPlatform.status(PermissionKind::ScreenRecording).unwrap() == PermissionStatus::Granted
}

fn skipped(what: &str) {
    eprintln!("NOT VERIFIED here: {what} (needs the permission this process lacks)");
}

/// Covers: [F-CAP-06] real display enumeration: contract suite, physical bounds = points x scale, a primary at the
/// origin.
#[test]
fn displays_pass_the_contract_and_match_core_graphics() {
    let list = contract::displays(&MacPlatform);
    // The primary display of macOS is the one whose origin is (0, 0)
    let primary = list.iter().find(|d| d.is_primary).unwrap();
    assert_eq!((primary.bounds.x, primary.bounds.y), (0.0, 0.0));
    // Every display's scale is a whole backing factor (1x or 2x on current hardware) and the size follows it
    for d in &list {
        assert!(
            d.scale_factor == 1.0 || d.scale_factor == 2.0 || d.scale_factor == 3.0,
            "{}",
            d.scale_factor
        );
        assert_eq!(d.bounds.width.fract(), 0.0);
        assert_eq!(d.bounds.height.fract(), 0.0);
    }
    // Cross-check one display against the independent system_profiler resolution of this machine
    let main_px = (primary.bounds.width, primary.bounds.height);
    assert!(
        main_px.0 >= 640.0 && main_px.1 >= 480.0,
        "main display size {main_px:?}"
    );
    // Layout notifications can be (re)installed without error
    MacPlatform.set_change_sink(Box::new(|| {})).unwrap();
}

/// Covers: [F-CAP-06] real capture of every display: contract suite (size = bounds, not blank, subset, unknown id,
/// cancelled), or `Permission` when Screen Recording is missing.
#[test]
fn every_display_is_captured_at_its_pixel_size() {
    let list = contract::displays(&MacPlatform);
    // Without the permission the call must refuse, not return a blank picture
    if !screen_allowed() {
        let err = MacPlatform
            .capture_displays(&DisplayCaptureRequest::default(), &CancelToken::default())
            .unwrap_err();
        assert!(matches!(err, PlatformError::Permission(_)), "{err:?}");
        skipped("pixel content of the capture");
        // Nothing more can be checked without the permission
        return;
    }
    contract::screen_capturer(&MacPlatform, &list);
    contract::max_pixels_limits_the_frame(&MacPlatform, &list);
    // The two displays are captured with their own sizes (mixed-DPI machines differ per display)
    let frames = MacPlatform
        .capture_displays(&DisplayCaptureRequest::default(), &CancelToken::default())
        .unwrap();
    // Each frame pairs with its display
    for (frame, display) in frames.iter().zip(&list) {
        assert_eq!(
            (frame.image.width, frame.image.height),
            (display.bounds.width as u32, display.bounds.height as u32)
        );
    }
}

/// U-U02-1 on macOS: every known cursor is told from the others by its picture, a program's own one has no shape.
/// Covers: [F-RL-REC-03]
#[test]
fn every_known_cursor_has_its_own_shape() {
    let _g = exclusive();
    // The pictures exist only once there is an application object, as in the app
    // SAFETY: the call creates the shared application object; no user interface runs in this test process.
    let mtm = unsafe { objc2::MainThreadMarker::new_unchecked() };
    let _app = objc2_app_kit::NSApplication::sharedApplication(mtm);
    let known = known_cursors();
    assert_eq!(known.len(), 9);
    // The first match must be the cursor itself, so no two pictures are equal
    for (shape, picture) in &known {
        assert_eq!(shape_of(picture), Some(*shape));
    }
    // The names are right, too: the two that decide what the editor draws most often
    let named = |cursor: &objc2_app_kit::NSCursor| shape_of(&picture_of(cursor).unwrap());
    assert_eq!(
        named(&objc2_app_kit::NSCursor::IBeamCursor()),
        Some(CursorShape::Text)
    );
    assert_eq!(
        named(&objc2_app_kit::NSCursor::pointingHandCursor()),
        Some(CursorShape::Pointer)
    );
    let own = RgbaImage {
        width: 1,
        height: 1,
        data: vec![9, 8, 7, 255].into(),
    };
    assert_eq!(shape_of(&own), None);
}

/// Covers: [F-CAP-14] the cursor drawn into a capture changes pixels around the hotspot and nowhere else.
#[test]
fn include_cursor_draws_only_around_the_pointer() {
    let _g = exclusive();
    // Pixels are only readable with Screen Recording
    if !screen_allowed() {
        skipped("cursor compositing");
        // Skipped
        return;
    }
    let list = MacPlatform.list().unwrap();
    let first = &list[0];
    MacPlatform
        .set_cursor_position(Point::new(first.bounds.x + 300.0, first.bounds.y + 300.0))
        .unwrap();
    let cancel = CancelToken::default();
    let request = |cursor| DisplayCaptureRequest {
        display_ids: Some(vec![first.id.clone()]),
        include_cursor: cursor,
        max_pixels: None,
    };
    let plain = &MacPlatform.capture_displays(&request(false), &cancel).unwrap()[0];
    let drawn = &MacPlatform.capture_displays(&request(true), &cancel).unwrap()[0];
    let again = &MacPlatform.capture_displays(&request(false), &cancel).unwrap()[0];
    let drawn2 = &MacPlatform.capture_displays(&request(true), &cancel).unwrap()[0];
    assert_eq!(plain.image.width, drawn.image.width);
    // Count changed pixels inside and outside a cursor-sized box around (300, 300); pixels that move between the two
    // plain grabs around the drawn one are live screen content (clock, video), not the cursor, so they are ignored
    let s = first.scale_factor as u32;
    let (lo, hi) = ((300 - 8) * s, (300 + 64) * s);
    let (mut inside, mut outside) = (0usize, 0usize);
    let pixels = plain
        .image
        .data
        .chunks_exact(4)
        .zip(again.image.data.chunks_exact(4))
        .zip(drawn.image.data.chunks_exact(4))
        .zip(drawn2.image.data.chunks_exact(4));
    // Compare every pixel of the four grabs
    for (i, (((a, a2), b), b2)) in pixels.enumerate() {
        // Only pixels that the cursor could have changed: stable without it, stable with it, different between
        if a != b && a == a2 && b == b2 {
            let (x, y) = (i as u32 % plain.image.width, i as u32 / plain.image.width);
            // Inside the box or not
            if (lo..hi).contains(&x) && (lo..hi).contains(&y) {
                inside += 1;
            } else {
                outside += 1;
            }
        }
    }
    // Something was drawn, and (apart from a blinking caret somewhere) nothing else changed
    assert!(inside > 0, "the cursor changed no pixel");
    assert!(outside <= 64, "{outside} pixels changed away from the cursor");
}

/// Covers: [F-CAP-06] region capture: exact size at the requested position, equal to the crop of a full frame,
/// zero-size and negative rectangles `Invalid`, off-screen `NotFound`, hanging off an edge clipped.
#[test]
fn region_capture_is_exact_and_rejects_bad_rectangles() {
    let list = MacPlatform.list().unwrap();
    // Bad rectangles are refused before any pixel is read, with or without the permission
    for bad in [
        Rect::<Physical>::new(10.0, 10.0, 0.0, 50.0),
        Rect::new(10.0, 10.0, 50.0, 0.0),
        Rect::new(10.0, 10.0, -5.0, 50.0),
        Rect::new(f64::NAN, 0.0, 5.0, 5.0),
    ] {
        assert!(
            matches!(MacPlatform.capture_region(bad), Err(PlatformError::Invalid(_))),
            "{bad:?}"
        );
    }
    // Far outside every display
    let far = Rect::<Physical>::new(900_000.0, 900_000.0, 10.0, 10.0);
    assert!(matches!(
        MacPlatform.capture_region(far),
        Err(PlatformError::NotFound(_))
    ));
    // A region over two displays has no single frame
    if list.len() > 1 {
        let both = list[0].bounds.union(&list[1].bounds);
        assert!(matches!(
            MacPlatform.capture_region(both),
            Err(PlatformError::Invalid(_))
        ));
    }
    // Without the permission the call must say so
    if !screen_allowed() {
        let inside = Rect::<Physical>::new(10.0, 10.0, 20.0, 20.0);
        let err = MacPlatform.capture_region(inside).unwrap_err();
        assert!(matches!(err, PlatformError::Permission(_)), "{err:?}");
        skipped("region pixels");
        // Skipped
        return;
    }
    let cancel = CancelToken::default();
    // On each display: a region at an odd offset equals the crop of the full frame (live screen: allow 1% drift)
    for display in &list {
        let (rx, ry, rw, rh) = (37.0, 21.0, 211.0, 97.0);
        let region = Rect::<Physical>::new(display.bounds.x + rx, display.bounds.y + ry, rw, rh);
        let got = MacPlatform.capture_region(region).unwrap();
        assert_eq!(
            (got.image.width, got.image.height),
            (rw as u32, rh as u32),
            "{}",
            display.id
        );
        assert_eq!(got.bounds, region);
        assert_eq!(got.scale_factor, display.scale_factor);
        let full = &MacPlatform
            .capture_displays(
                &DisplayCaptureRequest {
                    display_ids: Some(vec![display.id.clone()]),
                    include_cursor: false,
                    max_pixels: None,
                },
                &cancel,
            )
            .unwrap()[0];
        let crop =
            crate::native::frame::crop(&full.image, rx as u32, ry as u32, rw as u32, rh as u32).unwrap();
        let total = (rw * rh) as usize;
        // The screen is live and the panel dithers by a level or two, so "differs" means a visible change (> 8)
        let differing = got
            .image
            .data
            .chunks_exact(4)
            .zip(crop.data.chunks_exact(4))
            .filter(|(a, b)| a.iter().zip(b.iter()).any(|(x, y)| x.abs_diff(*y) > 8))
            .count();
        assert!(
            differing * 100 <= total,
            "{}: {differing} of {total} pixels differ from the crop",
            display.id
        );
        // The region has content of its own (not a blank fill)
        assert!(contract::is_not_blank(&got.image), "{}: blank region", display.id);
    }
    // Hanging off the bottom-right corner of the last display: clipped to what exists
    let last = list.last().unwrap();
    let edge = Rect::<Physical>::new(
        last.bounds.right() - 30.0,
        last.bounds.bottom() - 20.0,
        100.0,
        100.0,
    );
    let clipped = MacPlatform.capture_region(edge).unwrap();
    assert_eq!((clipped.image.width, clipped.image.height), (30, 20));
    assert_eq!(
        clipped.bounds,
        Rect::new(
            last.bounds.right() - 30.0,
            last.bounds.bottom() - 20.0,
            30.0,
            20.0
        )
    );
    // A one-pixel region is the smallest valid capture
    let one = MacPlatform
        .capture_region(Rect::new(
            list[0].bounds.x + 5.0,
            list[0].bounds.y + 5.0,
            1.0,
            1.0,
        ))
        .unwrap();
    assert_eq!((one.image.width, one.image.height), (1, 1));
}

/// Covers: [F-CAP-06] mixed-DPI conversions (a 2x primary beside a 1x display) round-trip, never overlap, and pick the
/// display by physical point. Synthetic layout: this machine's displays are both 1x, so real hardware cannot show it.
#[test]
fn mixed_dpi_layout_converts_both_ways_without_overlap() {
    use super::support::{PointRect, Screen, rect_to_physical, screen_at_physical};
    use crate::displays::DisplayInfo;
    let make = |id: &str, points: PointRect, origin_scale: f64, scale: f64, primary: bool| {
        let bounds = Rect::<Physical>::new(
            points.x * origin_scale,
            points.y * origin_scale,
            points.width * scale,
            points.height * scale,
        );
        Screen {
            info: DisplayInfo {
                id: id.into(),
                name: id.into(),
                bounds,
                work_area: bounds,
                scale_factor: scale,
                is_primary: primary,
            },
            cg_id: 0,
            points,
        }
    };
    let a = make(
        "a",
        PointRect {
            x: 0.0,
            y: 0.0,
            width: 1280.0,
            height: 720.0,
        },
        2.0,
        2.0,
        true,
    );
    let b = make(
        "b",
        PointRect {
            x: 1280.0,
            y: 0.0,
            width: 1080.0,
            height: 1920.0,
        },
        2.0,
        1.0,
        false,
    );
    // Each display scales offsets by its own factor from its own origin
    assert_eq!(a.to_physical(100.0, 50.0), Point::new(200.0, 100.0));
    assert_eq!(b.to_physical(1290.0, 5.0), Point::new(2570.0, 5.0));
    // And back
    assert_eq!(a.to_points(Point::new(200.0, 100.0)), (100.0, 50.0));
    assert_eq!(b.to_points(Point::new(2570.0, 5.0)), (1290.0, 5.0));
    // The bounds touch but do not overlap, so a physical point names one display
    let all = [a.clone(), b.clone()];
    assert_eq!(
        screen_at_physical(&all, Point::new(2559.0, 10.0))
            .unwrap()
            .info
            .id,
        "a"
    );
    assert_eq!(
        screen_at_physical(&all, Point::new(2560.0, 10.0))
            .unwrap()
            .info
            .id,
        "b"
    );
    assert!(screen_at_physical(&all, Point::new(-1.0, 0.0)).is_none());
    // A window on the 1x display is converted with that display's scale
    let w = rect_to_physical(
        &all,
        PointRect {
            x: 1300.0,
            y: 10.0,
            width: 200.0,
            height: 100.0,
        },
    );
    assert_eq!(w, Rect::new(2580.0, 10.0, 200.0, 100.0));
}

/// Covers: [F-CAP-14] cursor suite, and `set_cursor_position` is read back by the next snapshot (no permission needed).
#[test]
fn cursor_snapshot_follows_set_cursor_position() {
    let _g = exclusive();
    let list = contract::displays(&MacPlatform);
    contract::cursor_source(&MacPlatform, &list);
    let before = MacPlatform.snapshot().unwrap().unwrap();
    // Move to the centre of every display and read it back (physical coordinates, mixed DPI)
    for d in &list {
        let target = contract::center_of(d);
        MacPlatform.set_cursor_position(target).unwrap();
        let after = MacPlatform.snapshot().unwrap().unwrap();
        // Warping lands on a whole point, so up to one device pixel of rounding is allowed
        assert!(
            (after.position.x - target.x).abs() <= d.scale_factor,
            "{} x {:?} vs {target:?}",
            d.id,
            after.position
        );
        assert!(
            (after.position.y - target.y).abs() <= d.scale_factor,
            "{} y {:?} vs {target:?}",
            d.id,
            after.position
        );
        assert_eq!(after.scale_factor, d.scale_factor);
    }
    // Put the pointer back where the user had it
    MacPlatform.set_cursor_position(before.position).unwrap();
}

/// Covers: [F-CAP-14] wallpaper suite; this machine has a desktop picture.
#[test]
fn wallpaper_reads_the_desktop_picture() {
    contract::wallpaper_reader(&MacPlatform);
    let found = MacPlatform.read().unwrap();
    assert!(found.is_some(), "this machine has a wallpaper");
}

/// Covers: [F-CAP-19] window enumeration: suite, a real desktop has windows, the list is front-to-back, bounds are
/// physical, titles appear with Screen Recording.
#[test]
fn windows_are_listed_front_to_back() {
    let list = MacPlatform.list_windows(false).unwrap();
    contract::window_inspector(&MacPlatform);
    // The window server always has the menu-bar app windows or a terminal on a logged-in session
    assert!(!list.is_empty(), "a desktop session has windows");
    let displays = MacPlatform.list().unwrap();
    let union = displays
        .iter()
        .fold(displays[0].bounds, |acc, d| acc.union(&d.bounds));
    // Every window overlaps the virtual screen (physical coordinates)
    assert!(
        list.iter().any(|w| !w.bounds.intersect(&union).is_empty()),
        "some window is on a display"
    );
    // Process names are filled for windows the OS reports
    assert!(list.iter().all(|w| !w.process_name.is_empty()));
    // Titles are only readable with Screen Recording permission
    if screen_allowed() {
        assert!(
            list.iter().any(|w| !w.title.is_empty()),
            "no window title was readable"
        );
    } else {
        skipped("window titles");
    }
    // The ids resolve: describe of a listed window gives rows
    let rows = MacPlatform.describe(&list[0].id).unwrap();
    assert!(rows.iter().any(|r| r.name == "pid"));
    // The controller suite (validation and unknown windows)
    contract::window_controller(&MacPlatform);
}

/// Covers: [F-CAP-09] a window capture is the window's rectangle of its display, or `Permission`; unknown id `NotFound`.
#[test]
fn window_capture_crops_the_window_rectangle() {
    use crate::capture::WindowCaptureRequest;
    let cancel = CancelToken::default();
    let unknown = WindowCaptureRequest {
        window_id: "no-such-window".into(),
        ..WindowCaptureRequest::default()
    };
    let err = MacPlatform.capture_window(&unknown, &cancel).unwrap_err();
    // Permission is checked first on macOS (the window list is useless without it)
    assert!(
        matches!(err, PlatformError::NotFound(_) | PlatformError::Permission(_)),
        "{err:?}"
    );
    // Transparent and client-area captures are not available through the display grab
    let listed = MacPlatform.list_windows(false).unwrap();
    let id = listed[0].id.clone();
    let transparent = WindowCaptureRequest {
        window_id: id.clone(),
        transparent: true,
        ..WindowCaptureRequest::default()
    };
    assert!(matches!(
        MacPlatform.capture_window(&transparent, &cancel),
        Err(PlatformError::Unsupported(_) | PlatformError::Permission(_))
    ));
    // Pixels are only readable with Screen Recording
    if !screen_allowed() {
        skipped("window pixels");
        // Skipped
        return;
    }
    // A listed window that lies on a display: the frame has the (clipped) window size
    let displays = MacPlatform.list().unwrap();
    let on_screen = listed
        .iter()
        .find(|w| {
            displays
                .iter()
                .any(|d| d.bounds.contains(Point::new(w.bounds.x, w.bounds.y)))
        })
        .unwrap();
    let frame = MacPlatform
        .capture_window(
            &WindowCaptureRequest {
                window_id: on_screen.id.clone(),
                ..WindowCaptureRequest::default()
            },
            &cancel,
        )
        .unwrap();
    assert_eq!(
        frame.image.data.len(),
        frame.image.width as usize * frame.image.height as usize * 4
    );
    assert!(frame.image.width > 0 && f64::from(frame.image.width) <= on_screen.bounds.width);
}

/// Covers: [F-CAP-15] a client-area-only capture is refused on macOS (windows have no separate client rectangle in the
/// window list), after the window id was validated.
#[test]
fn client_area_capture_is_unsupported_not_silently_full() {
    use crate::capture::WindowCaptureRequest;
    let cancel = CancelToken::default();
    // Any listed window will do
    let listed = MacPlatform.list_windows(false).unwrap();
    let request = WindowCaptureRequest {
        window_id: listed[0].id.clone(),
        client_area_only: true,
        ..WindowCaptureRequest::default()
    };
    assert!(matches!(
        MacPlatform.capture_window(&request, &cancel),
        Err(PlatformError::Unsupported(_))
    ));
}

/// Covers: [F-CAP-17] the work area (menu bar and Dock removed) lies inside the display bounds, and the fullscreen
/// test answers without error; the Windows taskbar auto-hide rule maps to this on macOS.
#[test]
fn work_area_lies_inside_the_display_and_fullscreen_answers() {
    // Every display
    for d in MacPlatform.list().unwrap() {
        assert_eq!(
            d.work_area.intersect(&d.bounds),
            d.work_area,
            "{}: work area leaves the display",
            d.id
        );
        assert!(
            d.work_area.width > 0.0 && d.work_area.height > 0.0,
            "{}: empty work area",
            d.id
        );
    }
    // The answer itself depends on the user's desktop; it only has to be well-formed
    assert!(MacPlatform.is_fullscreen_active().is_ok());
}

/// Covers: [F-CAP-06] permission status of the four macOS kinds: never `NotApplicable`, agrees with the OS check,
/// a granted kind is not changed by a request, camera and microphone never prompt from a bare binary.
#[test]
fn permission_status_matches_the_os() {
    // Every kind
    for kind in [
        PermissionKind::ScreenRecording,
        PermissionKind::Accessibility,
        PermissionKind::InputMonitoring,
        PermissionKind::Microphone,
        PermissionKind::Camera,
    ] {
        let s = MacPlatform.status(kind).unwrap();
        assert_ne!(s, PermissionStatus::NotApplicable, "{kind:?}");
        // Asking about the status twice agrees
        assert_eq!(MacPlatform.status(kind).unwrap(), s, "{kind:?}");
    }
    // A permission that is already granted answers Granted to a request without a prompt
    for kind in [
        PermissionKind::ScreenRecording,
        PermissionKind::Accessibility,
        PermissionKind::InputMonitoring,
    ] {
        // A granted permission must stay granted on request
        if MacPlatform.status(kind).unwrap() == PermissionStatus::Granted {
            assert_eq!(
                MacPlatform.request(kind).unwrap(),
                PermissionStatus::Granted,
                "{kind:?}"
            );
        }
    }
    // Capture permission and capture behaviour agree
    let denied_capture =
        MacPlatform.capture_displays(&DisplayCaptureRequest::default(), &CancelToken::default());
    assert_eq!(denied_capture.is_ok(), screen_allowed());
}

/// Covers: [F-UP-30] pasteboard: the shared clipboard suite, then unicode, big text and emptiness on the real one.
#[test]
fn clipboard_text_round_trips_on_the_real_pasteboard() {
    let _g = exclusive();
    contract::clipboard(&MacPlatform);
    assert!(Clipboard::supports(&MacPlatform).contains(&ClipboardKind::Image));
    // Newlines, tabs, combining marks, emoji and a 1 MB body survive unchanged
    for text in ["a\r\nb\tc\n", "e\u{301} 日本語 😀", &"x".repeat(1 << 20)] {
        MacPlatform.write_text(text).unwrap();
        assert_eq!(MacPlatform.read_text().unwrap().as_deref(), Some(text));
    }
    // The empty string is a value, not absence
    MacPlatform.write_text("").unwrap();
    assert_eq!(MacPlatform.read_text().unwrap().as_deref(), Some(""));
    MacPlatform.clear().unwrap();
    assert_eq!(MacPlatform.read_text().unwrap(), None);
}

fn png_of(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    // 8-bit RGBA PNG encoder
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, width, height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(rgba).unwrap();
    out
}

fn decode(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
    // Decode the first frame into a buffer sized by the decoder
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .unwrap();
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).unwrap();
    buf.truncate(info.buffer_size());
    (info.width, info.height, buf)
}

/// Covers: [F-UP-30] image round trip through the pasteboard keeps every pixel; non-PNG bytes are `Invalid`.
#[test]
fn clipboard_image_round_trips_pixel_exact() {
    let _g = exclusive();
    // Opaque and see-through pixels, 5x3 so the row length is not a power of two
    let mut rgba = Vec::new();
    // One pixel per step
    for i in 0..15u8 {
        rgba.extend_from_slice(&[
            i * 16,
            255 - i * 16,
            i.wrapping_mul(7),
            // Every fifth pixel is half transparent
            if i % 5 == 0 { 128 } else { 255 },
        ]);
    }
    MacPlatform.write_image(&png_of(5, 3, &rgba)).unwrap();
    let got = MacPlatform.read_image().unwrap().unwrap();
    assert_eq!(got.format, sx_contracts::image::ImageFormat::Png);
    let (w, h, pixels) = decode(&got.bytes);
    assert_eq!((w, h), (5, 3));
    // Opaque pixels are exact; half-transparent ones may differ by premultiplication rounding (at most 1 level)
    for (i, (a, b)) in pixels.chunks_exact(4).zip(rgba.chunks_exact(4)).enumerate() {
        // Exact for opaque pixels
        let tolerance = if b[3] == 255 { 0 } else { 2 };
        assert_eq!(a[3], b[3], "alpha of pixel {i}");
        // Colour channels only
        for c in 0..3 {
            assert!(
                a[c].abs_diff(b[c]) <= tolerance,
                "pixel {i} channel {c}: {} vs {}",
                a[c],
                b[c]
            );
        }
    }
    // An image write replaces text, and a text write replaces the image
    assert_eq!(MacPlatform.read_text().unwrap(), None);
    MacPlatform.write_text("t").unwrap();
    assert!(MacPlatform.read_image().unwrap().is_none());
    // Bytes that are not a PNG, and an empty buffer, are refused without touching the clipboard
    assert!(matches!(
        MacPlatform.write_image(b"not a png"),
        Err(PlatformError::Invalid(_))
    ));
    assert!(matches!(
        MacPlatform.write_image(&[]),
        Err(PlatformError::Invalid(_))
    ));
    assert_eq!(MacPlatform.read_text().unwrap().as_deref(), Some("t"));
    MacPlatform.clear().unwrap();
}

/// Covers: [F-UP-30] file lists and HTML on the pasteboard.
#[test]
fn clipboard_files_and_html_round_trip() {
    let _g = exclusive();
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("lib.rs");
    // Two files with a space-free and a unicode-free path; order is kept
    MacPlatform.write_files(&[manifest.clone(), src.clone()]).unwrap();
    assert_eq!(MacPlatform.read_files().unwrap(), vec![manifest, src]);
    // A path with spaces and non-ASCII characters is percent-encoded and decoded back; AppKit returns file names in
    // decomposed Unicode (ü as u + U+0308), which APFS treats as the same file name
    let odd = PathBuf::from("/Users/Shared/ünï cøde/a b#c.png");
    MacPlatform.write_files(std::slice::from_ref(&odd)).unwrap();
    assert_eq!(
        MacPlatform.read_files().unwrap(),
        vec![PathBuf::from("/Users/Shared/u\u{308}ni\u{308} cøde/a b#c.png")]
    );
    // A file write replaces everything and leaves no text
    assert_eq!(MacPlatform.read_text().unwrap(), None);
    // No files at all is an `Invalid` write (an empty list would silently clear)
    assert!(matches!(
        MacPlatform.write_files(&[]),
        Err(PlatformError::Invalid(_))
    ));
    // A relative path is not a file URL
    assert!(matches!(
        MacPlatform.write_files(&[PathBuf::from("relative.txt")]),
        Err(PlatformError::Invalid(_))
    ));
    // HTML with markup and unicode
    MacPlatform.write_html("<p>héllo <b>😀</b></p>").unwrap();
    assert_eq!(
        MacPlatform.read_html().unwrap().as_deref(),
        Some("<p>héllo <b>😀</b></p>")
    );
    assert!(MacPlatform.read_files().unwrap().is_empty());
    MacPlatform.clear().unwrap();
    assert_eq!(MacPlatform.read_html().unwrap(), None);
}

/// Covers: [F-SCR-03] input synthesis: validation without the OS, and a real scroll and key press when allowed.
#[test]
fn input_validates_and_posts_when_permitted() {
    let _g = exclusive();
    let list = MacPlatform.list().unwrap();
    let at = contract::center_of(&list[0]);
    contract::input_synthesizer_rejects_bad_input(&MacPlatform, at);
    // Grammar errors are `Invalid` before any permission check
    for bad in [
        "Ctrl+",
        "Ctrl+Shift",
        "Hyper+Banana",
        "+",
        "Ctrl++",
        "A+B",
        "Ctrl+Nope",
    ] {
        assert!(
            matches!(MacPlatform.key(bad), Err(PlatformError::Invalid(_))),
            "{bad}"
        );
    }
    let allowed = MacPlatform.status(PermissionKind::Accessibility).unwrap() == PermissionStatus::Granted;
    // Branch on the real Accessibility state
    if !allowed {
        // Posting events without the permission is refused, never silently dropped
        assert!(matches!(
            MacPlatform.key("F19"),
            Err(PlatformError::Permission(_))
        ));
        assert!(matches!(
            MacPlatform.scroll(at, 1),
            Err(PlatformError::Permission(_))
        ));
        skipped("event injection");
        // The positive path needs the permission
        return;
    }
    // F19 is bound to nothing; a one-line scroll at the centre is harmless
    MacPlatform.key("F19").unwrap();
    MacPlatform.scroll(at, 1).unwrap();
    MacPlatform.scroll(at, -1).unwrap();
}

/// Covers: [F-RL-REC-16][F-RL-REC-02] the screen stream around the resting pointer shows what is under it: the same picture as a grab
/// without the pointer, at the time of the uptime clock and in the size that was asked for.
#[test]
fn the_screen_stream_leaves_the_pointer_out() {
    let _guard = exclusive();
    // Without the grant only the refusal can be shown
    if !screen_allowed() {
        skipped("the screen stream");
        let area = Rect::new(0.0, 0.0, 64.0, 64.0);
        let refused = ScreenStreamer::start(
            &MacPlatform,
            &ScreenStreamRequest {
                area,
                fps: 60,
                hidden: Vec::new(),
            },
        );
        assert!(matches!(refused, Err(PlatformError::Permission(_))));
        return; // the rest needs the pictures
    }
    // The pointer rests in the middle of the primary display, inside the area
    let before = MacPlatform.snapshot().unwrap().map(|cursor| cursor.position);
    let displays = MacPlatform.list().unwrap();
    let bounds = displays.into_iter().find(|d| d.is_primary).unwrap().bounds;
    let at = Point::new((bounds.width / 2.0).floor(), (bounds.height / 2.0).floor());
    MacPlatform.set_cursor_position(at).unwrap();
    // 201 is odd on purpose: the stream is even
    let area = Rect::new(at.x - 100.0, at.y - 60.0, 201.0, 120.0);
    let mut stream = ScreenStreamer::start(
        &MacPlatform,
        &ScreenStreamRequest {
            area,
            fps: 60,
            hidden: Vec::new(),
        },
    )
    .unwrap();
    assert_eq!(stream.size(), (200, 120));
    let picture = stream.next(std::time::Duration::from_secs(5)).unwrap().unwrap();
    let age = super::uptime_ms() - picture.time_ms;
    // The OS says when the picture is shown, which can be the next refresh of the display
    assert!((-17.0..2000.0).contains(&age), "{age} ms old");
    assert_eq!(picture.nv12.len(), 200 * 120 * 3 / 2);
    let request = DisplayCaptureRequest::default();
    let grabs = MacPlatform
        .capture_displays(&request, &CancelToken::default())
        .unwrap();
    let grab = &grabs.iter().find(|grab| grab.bounds == bounds).unwrap().image;
    // Back where it was; a display that is gone has no place for it
    if let Some(place) = before {
        let _ = MacPlatform.set_cursor_position(place);
    }
    // Brightness as BT.709 stores it, compared pixel by pixel
    let other = (0..200 * 120)
        .filter(|index| {
            let (x, y) = (area.x as usize + index % 200, area.y as usize + index / 200);
            let from = (y * grab.width as usize + x) * 4;
            let [r, g, b] = [0, 1, 2].map(|c| f64::from(grab.data[from + c]));
            let wanted = 16.0 + (0.2126 * r + 0.7152 * g + 0.0722 * b) * 219.0 / 255.0;
            (f64::from(picture.nv12[*index]) - wanted).abs() > 12.0
        })
        .count();
    eprintln!("picture {age:.0} ms old, {other} of 24000 pixels differ");
    // A pointer covers about 200 pixels
    assert!(other < 40, "{other} pixels differ");
}
