//! The scrolling feature inside a real kernel: the `ScrollingCapture` job raises the window's signal.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::json;
use sx_contracts::origin::Origin;
use sx_feature_scrolling::{Scrolling, ScrollingSignal};
use sx_kernel::KernelBuilder;
use sx_kernel::testing::TestKernel;

/// Covers: [F-SCR-02] the hotkey job opens the window and starts a capture, once per request.
#[test]
fn the_job_command_raises_the_signal_once() {
    let signal = ScrollingSignal::new();
    let mut k = TestKernel::with(KernelBuilder::new().add(Scrolling::new(signal.clone())))
        .start()
        .unwrap();
    // Nothing asked yet
    assert!(!signal.take_open());
    k.dispatch_as(Origin::Hotkey, "scrolling.run", json!({})).unwrap();
    k.settle().unwrap();
    // The window opens and starts one capture
    assert!(signal.take_open());
    assert!(signal.take_start());
    // A taken request is gone
    assert!(!signal.take_open());
    assert!(!signal.take_start());
}
