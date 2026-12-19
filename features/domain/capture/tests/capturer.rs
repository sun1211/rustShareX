//! The screen capturer contract on the fixture screen: what a capturer of displays and windows must answer, as seen by
//! the capture feature. Ported from `$TS apps/desktop/test/capturer.test.ts`; the cases that exist only because of
//! Electron's `desktopCapturer` or the TypeScript native-helper fallback are listed as dropped in the R5-10 handoff.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;
use sx_contracts::cancel::{CancelSource, CancelToken};
use sx_geometry::{Physical, Rect};
use sx_platform::capture::{CaptureSupport, DisplayCaptureRequest, ScreenCapturer, WindowCaptureRequest};
use sx_platform::displays::Displays;
use sx_platform::error::PlatformError;
use sx_platform::fake::FixtureScreenCapturer;
use sx_platform::windows::WindowInfo;

/// The fixture screen of `layout`.
fn screen(layout: &str) -> FixtureScreenCapturer {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../fixtures/display-layouts")
        .join(layout);
    FixtureScreenCapturer::from_folder(&folder).unwrap()
}

/// A request for `ids` (`None` is every display).
fn request(ids: Option<&[&str]>) -> DisplayCaptureRequest {
    DisplayCaptureRequest {
        display_ids: ids.map(|ids| ids.iter().map(|s| (*s).to_owned()).collect()),
        include_cursor: false,
        max_pixels: None,
    }
}

/// Covers: [F-CAP-06]
/// Ports: R5-10 capturer#1
#[test]
fn lists_displays_in_physical_pixels_and_marks_the_primary() {
    // Two displays of different density.
    let displays = screen("two-mixed-dpi").list().unwrap();
    // 1. Physical bounds per display; the first one is the primary.
    assert_eq!(displays.len(), 2);
    assert_eq!(displays[0].bounds, Rect::<Physical>::new(0.0, 0.0, 400.0, 300.0));
    assert_eq!(
        displays[1].bounds,
        Rect::<Physical>::new(400.0, 0.0, 600.0, 400.0)
    );
    assert!(displays[0].is_primary && !displays[1].is_primary);
    assert_eq!(displays[1].scale_factor, 2.0);
}

/// Covers: [F-CAP-06] [F-CAP-14]
/// Ports: R5-10 capturer#3
#[test]
fn captures_every_display_at_its_physical_size_with_physical_bounds_and_raw_pixels() {
    let frames = screen("two-mixed-dpi")
        .capture_displays(&request(None), &CancelToken::default())
        .unwrap();
    // Each frame has the size of its display and 4 bytes per pixel.
    assert_eq!(frames.len(), 2);
    assert_eq!((frames[0].image.width, frames[0].image.height), (400, 300));
    assert_eq!((frames[1].image.width, frames[1].image.height), (600, 400));
    assert_eq!(frames[1].bounds, Rect::<Physical>::new(400.0, 0.0, 600.0, 400.0));
    assert_eq!(frames[0].image.data.len(), 400 * 300 * 4);
}

/// Covers: [F-CAP-06] [F-CAP-14]
/// Ports: R5-10 capturer#6
#[test]
fn captures_only_the_requested_displays_and_rejects_unknown_ids() {
    let capturer = screen("two-mixed-dpi");
    // 1. Only display 2.
    let frames = capturer
        .capture_displays(&request(Some(&["2"])), &CancelToken::default())
        .unwrap();
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].bounds.x, 400.0);
    // 2. An unknown id fails the whole call.
    let error = capturer
        .capture_displays(&request(Some(&["1", "9"])), &CancelToken::default())
        .unwrap_err();
    assert!(matches!(error, PlatformError::NotFound(_)));
}

/// Covers: [F-CAP-06] [F-CAP-14]
/// Ports: R5-10 capturer#7 capturer#20
#[test]
fn a_denied_screen_recording_permission_fails_before_grabbing_and_works_again_once_granted() {
    let capturer = screen("single");
    // 1. Denied: the permission error, with no frame.
    capturer.set_screen_denied(true);
    let error = capturer
        .capture_displays(&request(None), &CancelToken::default())
        .unwrap_err();
    assert!(matches!(error, PlatformError::Permission(_)));
    // 2. Granted again: the same call works.
    capturer.set_screen_denied(false);
    assert_eq!(
        capturer
            .capture_displays(&request(None), &CancelToken::default())
            .unwrap()
            .len(),
        1
    );
}

/// Covers: [F-CAP-06] [F-CAP-14]
/// Ports: R5-10 capturer#9
#[test]
fn a_cancelled_signal_stops_the_capture() {
    let token = CancelToken::default();
    token.cancel();
    let error = screen("single")
        .capture_displays(&request(None), &token)
        .unwrap_err();
    assert!(matches!(error, PlatformError::Cancelled));
}

/// A window of the fixture desktop.
fn window(id: &str, bounds: Rect<Physical>) -> WindowInfo {
    WindowInfo {
        id: id.to_owned(),
        title: "Editor".to_owned(),
        process_name: "code".to_owned(),
        bounds,
        is_minimized: false,
        is_maximized: false,
        parent_id: None,
    }
}

/// Covers: [F-CAP-06] [F-CAP-14]
/// Ports: R5-10 capturer#10 capturer#11
#[test]
fn window_capture_crops_the_display_holding_the_window_and_an_unknown_window_fails() {
    let known = window("w", Rect::new(10.0, 20.0, 100.0, 50.0));
    let capturer = screen("single").with_windows(vec![known]);
    // Without a window list the capability is absent.
    assert!(!screen("single").supports().contains(&CaptureSupport::Window));
    assert!(capturer.supports().contains(&CaptureSupport::Window));
    let ask = |id: &str| WindowCaptureRequest {
        window_id: id.to_owned(),
        include_cursor: false,
        transparent: false,
        client_area_only: false,
    };
    // 1. The picture is the window's rectangle, relative to its display.
    let frame = capturer
        .capture_window(&ask("w"), &CancelToken::default())
        .unwrap();
    assert_eq!((frame.image.width, frame.image.height), (100, 50));
    assert_eq!(frame.bounds, Rect::<Physical>::new(10.0, 20.0, 100.0, 50.0));
    // 2. An unknown window is not found.
    let error = capturer
        .capture_window(&ask("nope"), &CancelToken::default())
        .unwrap_err();
    assert!(matches!(error, PlatformError::NotFound(_)));
}

/// Covers: [F-CAP-06]
/// Ports: R5-10 capturer#17
#[test]
fn intersect_returns_the_overlap_or_an_empty_rectangle() {
    let a = Rect::<Physical>::new(0.0, 0.0, 100.0, 100.0);
    // 1. The overlap.
    assert_eq!(
        a.intersect(&Rect::new(50.0, 50.0, 100.0, 100.0)),
        Rect::new(50.0, 50.0, 50.0, 50.0)
    );
    // 2. No overlap: empty.
    assert!(a.intersect(&Rect::new(200.0, 200.0, 10.0, 10.0)).is_empty());
}

/// Covers: [F-CAP-17]
/// Ports: R5-10 capturer#18 capturer#19
#[test]
fn the_fixture_screen_lists_the_layouts_displays_offers_no_window_capture_and_rejects_a_layout_without_displays()
 {
    let capturer = screen("two-mixed-dpi");
    // 1. Two displays with their images; window capture is not offered.
    assert_eq!(capturer.list().unwrap().len(), 2);
    assert_eq!(
        capturer
            .capture_displays(&request(None), &CancelToken::default())
            .unwrap()
            .len(),
        2
    );
    assert!(!capturer.supports().contains(&CaptureSupport::Window));
    // 2. A folder without a layout is rejected.
    let missing = Path::new(env!("CARGO_MANIFEST_DIR")).join("no-such-layout");
    assert!(FixtureScreenCapturer::from_folder(&missing).is_err());
}
