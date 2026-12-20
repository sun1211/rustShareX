//! The scrolling hub wakes the UI when the capture loop changes what the window shows (plan v6 card R-01, RC3): the loop runs on
//! its own thread, so a window that has no frame of its own to draw must be told, and does not have to poll the hub.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use sx_feature_scrolling::hub::{ScrollingBackend, ScrollingHub};
use sx_stitching::{ScrollingEvent, ScrollingMessage, ScrollingOptions, ScrollingState};

/// A backend that does nothing: the hub's own behaviour is under test.
struct Null;

impl ScrollingBackend for Null {
    fn start_stop(&self) {}
    fn upload(&self) {}
    fn copy(&self) {}
    fn save_options(&self, _options: ScrollingOptions) {}
    fn open_url(&self, _url: &str) {}
}

/// A hub with a waker that counts its calls.
fn hub_with_counter() -> (Arc<ScrollingHub>, Arc<AtomicUsize>) {
    // The hub is the real one; only its backend does nothing
    let hub = ScrollingHub::new(Arc::new(Null), ScrollingOptions::default());
    let wakes = Arc::new(AtomicUsize::new(0));
    // The waker the app installs, here a counter instead of a repaint request
    let counter = Arc::clone(&wakes);
    hub.set_waker(Arc::new(move || {
        counter.fetch_add(1, Ordering::SeqCst);
    }));
    // The test reads the counter after its reports
    (hub, wakes)
}

/// Covers: [RC3] [R-01] every event of the loop, the stitched picture and the border wake the UI once, and a hub that only
/// waits wakes nothing.
#[test]
fn what_the_loop_reports_wakes_the_ui() {
    let (hub, wakes) = hub_with_counter();
    // Nothing reported: nothing woke
    assert_eq!(wakes.load(Ordering::SeqCst), 0);
    hub.apply(&ScrollingEvent::State(ScrollingState::Capturing));
    hub.apply(&ScrollingEvent::Message(ScrollingMessage::Capturing));
    hub.apply(&ScrollingEvent::Progress {
        width: 10,
        height: 20,
        frames: 1,
    });
    hub.set_preview(vec![1, 2, 3]);
    hub.set_border(Some((0, 0, 10, 10)));
    // Five reports, five wakes
    assert_eq!(wakes.load(Ordering::SeqCst), 5);
    // And the change is what the window reads on that frame
    assert_eq!(hub.snapshot().state, ScrollingState::Capturing);
}

/// Covers: [RC3] [R-01] a hub without a waker (a test, a build without a UI) still takes the reports.
#[test]
fn a_hub_without_a_waker_still_takes_the_reports() {
    let hub = ScrollingHub::new(Arc::new(Null), ScrollingOptions::default());
    hub.apply(&ScrollingEvent::State(ScrollingState::Capturing));
    assert_eq!(hub.snapshot().state, ScrollingState::Capturing);
}
