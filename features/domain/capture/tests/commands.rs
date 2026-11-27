//! The capture commands on the test kernel with the fake platform: a capture becomes `ImageCaptured` with a blob, the
//! state tells what happened, and the completion commands accept only the job origin.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::json;
use std::sync::{Arc, Mutex};
use sx_contracts::events::capture::ImageCaptured;
use sx_contracts::origin::Origin;
use sx_feature_capture::{Capture, CaptureAdapters, CaptureState};
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_kernel::{Feature, FeatureKind, InstallError, Installer, KernelBuilder};

/// Stands in for the tasks feature: records the size of the pixels of every `ImageCaptured`.
#[derive(Clone, Default)]
struct Listener {
    seen: Arc<Mutex<Vec<(u64, u32, u32)>>>,
}

impl Feature for Listener {
    fn id(&self) -> &'static str {
        "listener"
    }
    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }
    fn requires(&self) -> &'static [&'static str] {
        &[]
    }
    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        let seen = Arc::clone(&self.seen);
        ins.subscribe::<ImageCaptured>(move |e, view, _rx| {
            // The blob is visible while the event is handled; keep its size.
            if let Some(blob) = view.blob(e.blob)
                && let sx_kernel::blobs::BlobData::Rgba { width, height, .. } = &*blob
            {
                seen.lock().unwrap().push((e.task.0, *width, *height));
            }
        });
        Ok(())
    }
}

/// A kernel with the capture feature on the fake platform and the listener.
fn kernel() -> (TestKernel, Listener) {
    // The fake platform, the listener and the capture feature on a started kernel.
    let platform = fake_platform();
    let listener = Listener::default();
    let capture = Capture::new(&platform, CaptureAdapters::headless());
    let k = TestKernel::with(KernelBuilder::new().add(listener.clone()).add(capture))
        .platform(platform)
        .start()
        .unwrap();
    (k, listener)
}

/// Starts `id` as the job origin does and waits for the job and its completion command.
fn run(k: &mut TestKernel, id: &str, params: serde_json::Value) {
    k.dispatch_as(Origin::Job, id, params).unwrap();
    k.settle().unwrap();
}

fn state(k: &TestKernel) -> CaptureState {
    k.view().get::<CaptureState>().unwrap().clone()
}

/// Covers: [F-CAP-01]
#[test]
fn a_fullscreen_capture_announces_an_image_with_its_pixels_and_updates_the_state() {
    let (mut k, listener) = kernel();
    run(&mut k, "capture.fullscreen", json!({}));
    // One image of the fixture screen, with the first task id.
    assert_eq!(*listener.seen.lock().unwrap(), [(1, 320, 200)]);
    let s = state(&k);
    assert_eq!(
        (s.captured, s.in_flight, s.last_task, s.last_kind.as_deref()),
        (1, 0, Some(1), Some("fullscreen"))
    );
    // The next capture gets the next id.
    run(&mut k, "capture.fullscreen", json!({}));
    assert_eq!(listener.seen.lock().unwrap().last().unwrap().0, 2);
}

/// Covers: [F-CAP-01]
#[test]
fn a_capture_that_ends_empty_or_fails_makes_no_image_and_is_counted() {
    let (mut k, listener) = kernel();
    // 1. A monitor index that does not exist ends empty.
    run(&mut k, "capture.monitor", json!({ "monitorIndex": 9 }));
    // 2. A custom region nobody configured ends empty too.
    run(&mut k, "capture.custom_region", json!({}));
    assert!(listener.seen.lock().unwrap().is_empty());
    let s = state(&k);
    assert_eq!((s.captured, s.empty, s.failed, s.in_flight), (0, 2, 0, 0));
}

/// Covers: [F-CAP-01]
#[test]
fn the_completion_commands_accept_only_the_job_origin() {
    let (mut k, listener) = kernel();
    // A forged completion from any other origin is refused and creates nothing.
    for origin in Origin::ALL.into_iter().filter(|o| *o != Origin::Job) {
        assert!(
            k.dispatch_as(origin, "capture.done", json!({ "capture": 1 }))
                .is_err(),
            "{origin:?}"
        );
        assert!(
            k.dispatch_as(origin, "capture.failed", json!({})).is_err(),
            "{origin:?}"
        );
    }
    k.settle().unwrap();
    assert!(listener.seen.lock().unwrap().is_empty());
    assert_eq!(state(&k).captured, 0);
}

/// Covers: [F-CAP-01]
#[test]
fn every_kind_has_a_command_a_ui_can_start() {
    let (mut k, _) = kernel();
    // The kinds that need no picked window or overlay start and end without a crash.
    for id in [
        "capture.fullscreen",
        "capture.active_monitor",
        "capture.active_window",
        "capture.custom_window",
        "capture.region",
        "capture.last_region",
        "capture.window",
    ] {
        k.dispatch_as(Origin::Ui, id, json!({})).unwrap();
        k.settle().unwrap();
    }
    assert_eq!(state(&k).in_flight, 0);
}
