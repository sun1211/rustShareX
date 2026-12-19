//! Plan v6 card L7: the capture warm-up keeps its purpose (the OS set-up of the first real grab) but never asks for a full display.
//!
//! Original: none. Spec: card L7 ("the warm-up never allocates a full display: `max_pixels` of 64").

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::{Arc, Mutex};

use sharex_desktop::capture_bridge::DesktopWarmHost;
use sx_contracts::cancel::Cancel;
use sx_feature_capture::warmup::WarmupHost;
use sx_platform::capture::{
    CaptureSupport, CapturedFrame, DisplayCaptureRequest, ScreenCapturer, WindowCaptureRequest,
};
use sx_platform::error::{PlatformError, PlatformResult};
use sx_platform::fake::FakePermissions;
use sx_platform::permissions::{PermissionKind, PermissionStatus};

/// A capturer that remembers every display request and returns no frame.
#[derive(Default)]
struct Recorder {
    requests: Mutex<Vec<DisplayCaptureRequest>>,
}

impl ScreenCapturer for Recorder {
    fn supports(&self) -> Vec<CaptureSupport> {
        vec![CaptureSupport::Displays]
    }

    fn capture_displays(
        &self,
        request: &DisplayCaptureRequest,
        _cancel: &dyn Cancel,
    ) -> PlatformResult<Vec<CapturedFrame>> {
        self.requests.lock().unwrap().push(request.clone());
        Ok(Vec::new())
    }

    fn capture_window(
        &self,
        _request: &WindowCaptureRequest,
        _cancel: &dyn Cancel,
    ) -> PlatformResult<CapturedFrame> {
        Err(PlatformError::Unsupported("capture.window"))
    }
}

/// The warm call asks for a 64-pixel frame of every display, with no cursor: the picture is dropped, only the OS set-up matters.
#[test]
fn the_warm_up_asks_for_a_tiny_frame() {
    let capturer = Arc::new(Recorder::default());
    let permissions = FakePermissions::new();
    permissions.set(PermissionKind::ScreenRecording, PermissionStatus::Granted);
    let host = DesktopWarmHost {
        permissions: Arc::new(permissions),
        capturer: capturer.clone(),
        clock: Arc::new(|| 0),
    };
    assert!(host.enabled(), "the permission is granted, so warming is allowed");
    // One warm call is one grab, and the recorder keeps what was asked
    host.call("warm").unwrap();
    let seen = capturer.requests.lock().unwrap().clone();
    assert_eq!(seen.len(), 1, "one grab per warm call");
    assert_eq!(
        seen[0].max_pixels,
        Some(64),
        "a warm-up never asks for a whole display"
    );
    assert!(!seen[0].include_cursor);
}
