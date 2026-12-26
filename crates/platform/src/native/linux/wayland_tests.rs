//! Native tests of the Wayland displays and the portal capture (R5-02, FS-05-14) in a real Wayland session.
//!
//! The first capture opens the question of the desktop portal, which a person answers. Outside such a session every test says so on
//! stderr. Run: `cargo test -p sx-platform --features native-tests wayland_tests -- --nocapture`.

// A test module of its own cfg: the test-only allowances apply here, and stderr is how a skip is reported
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stderr)]

use super::{LinuxPlatform, wayland};
use crate::capture::{CaptureSupport, DisplayCaptureRequest, ScreenCapturer, WindowCaptureRequest};
use crate::displays::Displays;
use crate::error::PlatformError;
use sx_contracts::cancel::CancelToken;

/// Whether this is a Wayland session; says so when it is not.
fn in_session() -> bool {
    // The X11 tests cover the other sessions
    if !wayland::is_session() {
        eprintln!("NOT VERIFIED: no Wayland session");
    }
    wayland::is_session()
}

/// Covers: [FS-05-14] every output of the compositor is a display with a size, a name of its own and a scale; one is primary.
#[test]
fn outputs_are_displays() {
    // These need a compositor
    if !in_session() {
        // The message of `in_session` tells it
        return;
    }
    crate::contract::displays(&LinuxPlatform);
    // For a look at what the compositor said
    for display in LinuxPlatform.list().unwrap() {
        eprintln!("{display:?}");
    }
}

/// Covers: [FS-05-14] plan case "every display is captured at its pixel size": one opaque frame per display, the asked one alone, and a
/// limited one; windows are refused.
#[test]
fn every_display_is_captured_at_its_pixel_size() {
    // These need a compositor
    if !in_session() {
        // The message of `in_session` tells it
        return;
    }
    let displays = LinuxPlatform.list().unwrap();
    let cancel = CancelToken::default();
    let capture = |request: &DisplayCaptureRequest| LinuxPlatform.capture_displays(request, &cancel).unwrap();
    let frames = capture(&DisplayCaptureRequest::default());
    assert_eq!(frames.len(), displays.len());
    // The frames come in the order of the displays
    for (frame, display) in frames.iter().zip(&displays) {
        assert_eq!(frame.bounds, display.bounds);
        assert_eq!(
            (f64::from(frame.image.width), f64::from(frame.image.height)),
            (display.bounds.width, display.bounds.height)
        );
        assert!(frame.image.data.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
        eprintln!("{} starts with {:?}", display.id, &frame.image.data[..4]);
    }
    // The last one alone, and only a corner of it
    let last = displays.last().unwrap();
    let corner = capture(&DisplayCaptureRequest {
        display_ids: Some(vec![last.id.clone()]),
        max_pixels: Some(10),
        ..DisplayCaptureRequest::default()
    });
    assert_eq!(corner.len(), 1);
    assert_eq!((corner[0].image.width, corner[0].image.height), (10, 10));
    assert_eq!(corner[0].image.data[..4], frames.last().unwrap().image.data[..4]);
    // What the portal cannot do is not offered
    assert_eq!(LinuxPlatform.supports(), [CaptureSupport::Displays]);
    let window = LinuxPlatform.capture_window(&WindowCaptureRequest::default(), &cancel);
    assert!(matches!(window, Err(PlatformError::Unsupported(_))));
}
