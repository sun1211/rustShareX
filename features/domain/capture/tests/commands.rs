//! The capture commands on the test kernel with the fake platform: a capture becomes `ImageCaptured` with a blob, the
//! state tells what happened, and the completion commands accept only the job origin.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::json;
use std::sync::{Arc, Mutex};
use sx_contracts::events::capture::{ImageCaptured, RegionPicked};
use sx_contracts::origin::Origin;
use sx_feature_capture::{Capture, CaptureAdapters, CaptureState};
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_kernel::{Feature, FeatureKind, InstallError, Installer, KernelBuilder};

/// Stands in for the tasks feature: records the size of the pixels of every `ImageCaptured`.
/// Width, height, x and y of one picked region.
type Region = (u32, u32, f64, f64);

#[derive(Clone, Default)]
struct Listener {
    seen: Arc<Mutex<Vec<(u64, u32, u32)>>>,
    /// The after-capture flags each image came with.
    flags: Arc<Mutex<Vec<Option<u32>>>>,
    /// The effective task settings each image came with.
    task_settings: Arc<Mutex<Vec<Option<serde_json::Value>>>>,
    /// Size and place of each picked region.
    regions: Arc<Mutex<Vec<Region>>>,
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
        let flags = Arc::clone(&self.flags);
        let task_settings = Arc::clone(&self.task_settings);
        let regions = Arc::clone(&self.regions);
        // A picked region carries its pixels and place but no task.
        ins.subscribe::<RegionPicked>(move |e, view, _rx| {
            // Only a picture blob carries pixels
            if let Some(blob) = view.blob(e.blob)
                && let sx_kernel::blobs::BlobData::Rgba { width, height, .. } = &*blob
            {
                regions.lock().unwrap().push((*width, *height, e.x, e.y));
            }
        });
        ins.subscribe::<ImageCaptured>(move |e, view, _rx| {
            flags.lock().unwrap().push(e.after_capture);
            task_settings.lock().unwrap().push(e.task_settings.clone());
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

/// An overlay that picks a fixed rectangle at once.
struct Picks;

impl sx_feature_capture::RegionSelector for Picks {
    fn select(
        &self,
        _request: &sx_feature_capture::SelectRequest<'_>,
    ) -> Option<sx_feature_capture::Selection> {
        Some(sx_feature_capture::Selection {
            rect: sx_geometry::Rect::new(20.0, 10.0, 100.0, 50.0),
            window_id: None,
            annotated: None,
        })
    }
}

/// A kernel with the capture feature on the fake platform and the listener.
fn kernel() -> (TestKernel, Listener) {
    kernel_with(CaptureAdapters::headless())
}

/// Like `kernel`, with these shell adapters.
fn kernel_with(adapters: CaptureAdapters) -> (TestKernel, Listener) {
    // The fake platform, the listener and the capture feature on a started kernel.
    let platform = fake_platform();
    let listener = Listener::default();
    let capture = Capture::new(&platform, adapters);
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

/// Covers: [F-CAP-01] FR-21 (ADR 0023): the effective task settings of a run travel with its picture, so the task is saved,
/// named and uploaded by them. A run that brought none (a menu item, a control call) sends none, so its task follows the
/// settings document and not the schema defaults.
#[test]
fn the_task_settings_of_a_run_travel_with_its_picture() {
    let (mut k, listener) = kernel();
    // 1. No settings, an empty object and null: the task follows the document
    run(&mut k, "capture.fullscreen", json!({}));
    run(&mut k, "capture.fullscreen", json!({ "settings": {} }));
    run(&mut k, "capture.fullscreen", json!({ "settings": null }));
    // 2. A workflow's settings, by either name a caller uses
    let own = json!({ "ImageSettings": { "ImageFormat": "JPEG" }, "UploadSettings": { "NameFormatPattern": "wf_%i" } });
    run(&mut k, "capture.fullscreen", json!({ "settings": own }));
    run(&mut k, "capture.fullscreen", json!({ "taskSettings": own }));
    assert_eq!(
        *listener.task_settings.lock().unwrap(),
        [None, None, None, Some(own.clone()), Some(own)]
    );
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

/// Covers: [F-CAP-01] [FS-05-01]
#[test]
fn a_capture_without_settings_uses_the_default_after_capture_tasks_and_the_flags_travel_with_the_image() {
    let (mut k, listener) = kernel();
    // 1. No settings at all (a menu item or a control call): the default flags, not an empty set.
    run(&mut k, "capture.fullscreen", json!({}));
    let default = listener.flags.lock().unwrap()[0].unwrap();
    assert_ne!(default, 0);
    // 2. Explicit settings of the run win.
    run(
        &mut k,
        "capture.fullscreen",
        json!({ "settings": { "AfterCaptureJob": "SaveImageToFile" } }),
    );
    let own = listener.flags.lock().unwrap()[1].unwrap();
    assert_eq!(
        own,
        sx_contracts::flags::AfterCaptureTasks::SAVE_IMAGE_TO_FILE.bits()
    );
}

/// Covers: [F-CAP-01]
#[test]
fn a_region_shot_announces_the_picked_pixels_without_an_image_task() {
    let adapters = CaptureAdapters {
        selector: Arc::new(Picks),
        ..CaptureAdapters::headless()
    };
    let (mut k, listener) = kernel_with(adapters);
    run(&mut k, "capture.region_shot", json!({}));
    // 1. The region arrives as pixels with its place; no image task was announced.
    assert_eq!(*listener.regions.lock().unwrap(), [(100, 50, 20.0, 10.0)]);
    assert!(listener.seen.lock().unwrap().is_empty());
    assert_eq!(state(&k).captured, 0);
    // 2. A cancelled pick announces nothing.
    let (mut k, listener) = kernel();
    run(&mut k, "capture.region_shot", json!({}));
    assert!(listener.regions.lock().unwrap().is_empty());
    // 3. The completion is job-only.
    assert!(
        k.dispatch_as(
            Origin::Control,
            "capture.region_shot_done",
            json!({ "capture": 1 })
        )
        .is_err()
    );
}
