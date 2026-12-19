//! The marks that split the time of a capture hotkey (plan v6 card P-05, owner decision D20): the press the hotkeys feature
//! accepted, and the two ends of a full-size screen grab.
//!
//! Original: none. The trace is `crate::perf`; this module only decides where three of its marks are written, because the
//! feature crates that run the hotkey and the grab cannot name the app's trace.
//!
//! The marks are static names without user content (convention §13). Each is written every time its event happens, so the
//! harness reads the first line after the press it started from, like `overlay_first_frame`.

use std::sync::Arc;
use sx_contracts::cancel::Cancel;
use sx_feature_hotkeys::Pressed;
use sx_kernel::{Feature, FeatureKind, InstallError, Installer};
use sx_platform::capture::{
    CaptureSupport, CapturedFrame, DisplayCaptureRequest, OwnWindowRequest, ScreenCapturer,
    WindowCaptureRequest,
};
use sx_platform::error::PlatformResult;

/// Where a mark is written: the app's trace in the app, a recorder in a test.
pub type Mark = Arc<dyn Fn(&'static str) + Send + Sync>;

/// The mark of the app's own trace.
pub fn app_mark() -> Mark {
    Arc::new(crate::perf::mark)
}

/// A capturer that writes `grab_started` before and `grab_done` after each full-size grab of the capturer it wraps.
///
/// A grab cut to a corner (`max_pixels`, the warm-up's 64 pixels) is not the grab of a capture and writes nothing, so the
/// first `grab_started` after a press is the capture's own.
pub struct MarkedCapturer {
    inner: Arc<dyn ScreenCapturer>,
    mark: Mark,
}

/// Wraps `inner`; the marks go to `mark`.
pub fn marked(inner: Arc<dyn ScreenCapturer>, mark: Mark) -> Arc<dyn ScreenCapturer> {
    Arc::new(MarkedCapturer { inner, mark })
}

impl ScreenCapturer for MarkedCapturer {
    fn supports(&self) -> Vec<CaptureSupport> {
        self.inner.supports()
    }

    fn capture_displays(
        &self,
        request: &DisplayCaptureRequest,
        cancel: &dyn Cancel,
    ) -> PlatformResult<Vec<CapturedFrame>> {
        // A warm-up grab is a corner of the screen: it is not the grab the user waits for
        if request.max_pixels.is_some() {
            return self.inner.capture_displays(request, cancel);
        }
        (self.mark)(crate::perf::GRAB_STARTED);
        let frames = self.inner.capture_displays(request, cancel);
        // Written whether the grab worked or not: the time was spent either way
        (self.mark)(crate::perf::GRAB_DONE);
        frames
    }

    fn capture_window(
        &self,
        request: &WindowCaptureRequest,
        cancel: &dyn Cancel,
    ) -> PlatformResult<CapturedFrame> {
        self.inner.capture_window(request, cancel)
    }

    fn capture_own_window(
        &self,
        request: &OwnWindowRequest,
        cancel: &dyn Cancel,
    ) -> PlatformResult<CapturedFrame> {
        self.inner.capture_own_window(request, cancel)
    }
}

/// Writes `hotkey_received` when the hotkeys feature accepts a press and asks its workflow to run.
pub struct HotkeyMarks(Mark);

impl HotkeyMarks {
    /// The feature that writes the mark to `mark`.
    pub fn new(mark: Mark) -> Self {
        Self(mark)
    }
}

impl Feature for HotkeyMarks {
    fn id(&self) -> &'static str {
        "hotkey-marks"
    }

    fn kind(&self) -> FeatureKind {
        // Installed after the catalog like the shell jobs, so it is a domain feature
        FeatureKind::Domain
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        let mark = Arc::clone(&self.0);
        // Only an accepted press is announced: a held key or a recording press never reaches this event
        ins.subscribe::<Pressed>(move |_event, _view, _reactions| mark(crate::perf::HOTKEY_RECEIVED));
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::Mutex;
    use sx_contracts::cancel::CancelToken;
    use sx_platform::fake::FixtureScreenCapturer;

    /// A `Mark` that keeps the names it was given, in order.
    fn recorder() -> (Mark, Arc<Mutex<Vec<&'static str>>>) {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let keep = Arc::clone(&seen);
        (Arc::new(move |name| keep.lock().unwrap().push(name)), seen)
    }

    /// The one-display fixture the e2e suites use, so the grab returns known pixels.
    fn fixture() -> FixtureScreenCapturer {
        let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/display-layouts/single");
        FixtureScreenCapturer::from_folder(&folder).expect("the one-display fixture loads")
    }

    /// Covers: [T3e][P2] a full-size grab writes `grab_started` before and `grab_done` after the grab, and returns the pictures
    #[test]
    fn a_full_size_grab_is_bracketed_by_its_two_marks() {
        let (mark, seen) = recorder();
        let capturer = marked(Arc::new(fixture()), mark);
        let frames = capturer
            .capture_displays(&DisplayCaptureRequest::default(), &CancelToken::default())
            .unwrap();
        // The wrapped capturer's answer is passed on untouched
        assert_eq!(frames.len(), 1);
        // Both marks, in this order, once each
        assert_eq!(*seen.lock().unwrap(), ["grab_started", "grab_done"]);
    }

    /// Covers: [T3e][P2] the warm-up's corner grab (`max_pixels`) writes no mark, so the first `grab_started` after a press is
    /// the capture's own
    #[test]
    fn a_warm_up_corner_grab_writes_no_mark() {
        let (mark, seen) = recorder();
        let capturer = marked(Arc::new(fixture()), mark);
        // The warm-up asks for a corner of each display: at most 64 pixels on a side
        let request = DisplayCaptureRequest {
            max_pixels: Some(64),
            ..DisplayCaptureRequest::default()
        };
        // The grab itself works, and nothing is recorded for it
        capturer
            .capture_displays(&request, &CancelToken::default())
            .unwrap();
        assert!(seen.lock().unwrap().is_empty(), "{:?}", seen.lock().unwrap());
    }

    /// Covers: [T3e][P2][C-16] a refused grab (no Screen Recording permission) still writes both marks and still returns the
    /// refusal: the time was spent, and the error is the caller's to handle
    #[test]
    fn a_refused_grab_writes_both_marks_and_keeps_its_error() {
        let (mark, seen) = recorder();
        let inner = fixture();
        // The OS refuses the screen, as it does without the Screen Recording permission
        inner.set_screen_denied(true);
        let capturer = marked(Arc::new(inner), mark);
        // The error comes back as the inner capturer gave it, and the two marks surround the attempt
        let result = capturer.capture_displays(&DisplayCaptureRequest::default(), &CancelToken::default());
        assert!(
            matches!(result, Err(sx_platform::error::PlatformError::Permission(_))),
            "{result:?}"
        );
        assert_eq!(*seen.lock().unwrap(), ["grab_started", "grab_done"]);
    }
}
