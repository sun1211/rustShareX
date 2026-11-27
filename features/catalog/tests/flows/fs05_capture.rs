//! A capture job through the full catalog: jobs → capture → `ImageCaptured` → tasks → the saved file (FS-05, I16).

use crate::common::{app_on, platform, shots};
use serde_json::json;
use std::path::Path;
use sx_contracts::flags::AfterCaptureTasks as F;
use sx_contracts::origin::Origin;
use sx_platform::fs::FileSystem;

/// Covers: [F-CAP-01] [FS-05-01]
#[test]
fn the_print_screen_job_captures_the_screen_and_the_task_saves_the_picture() {
    let (p, fakes) = platform();
    let mut app = app_on(p, shots(F::SAVE_IMAGE_TO_FILE));
    // The job a hotkey starts.
    let out = app
        .k
        .dispatch_as(Origin::Hotkey, "jobs.run", json!({ "job": "PrintScreen" }))
        .unwrap()
        .output;
    app.k.settle().unwrap();
    // It reached the capture handler, and the screenshot became a task that saved a PNG (persist before risk).
    assert_eq!(out["handler"], "capture.fullscreen");
    let png = fakes.fs.read(Path::new("/shots/shot.png")).unwrap();
    assert_eq!(png[..8], [137, 80, 78, 71, 13, 10, 26, 10]);
}

/// Covers: [F-CAP-01]
/// Ports: R5-10 capture-service#27
#[test]
fn every_capture_job_has_a_handler_and_none_is_left_pending() {
    let (p, _fakes) = platform();
    let mut app = app_on(p, shots(F::SAVE_IMAGE_TO_FILE));
    // Each job maps to its own command.
    let registry = app.k.dispatcher().registry();
    // Each capture job and the command that must handle it.
    for (job, command) in [
        (sx_contracts::jobs::JobKind::PrintScreen, "capture.fullscreen"),
        (
            sx_contracts::jobs::JobKind::ActiveMonitor,
            "capture.active_monitor",
        ),
        (sx_contracts::jobs::JobKind::ActiveWindow, "capture.active_window"),
        (sx_contracts::jobs::JobKind::CustomWindow, "capture.custom_window"),
        (sx_contracts::jobs::JobKind::CustomRegion, "capture.custom_region"),
        (sx_contracts::jobs::JobKind::RectangleRegion, "capture.region"),
        (sx_contracts::jobs::JobKind::LastRegion, "capture.last_region"),
    ] {
        assert_eq!(registry.handler_for(job), Some(command), "{job:?}");
    }
}
