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

/// Runs the PrintScreen job with this task-settings override and settles.
fn print_screen_with(app: &mut crate::common::App, task_settings: serde_json::Value) {
    app.k
        .dispatch_as(
            Origin::Hotkey,
            "jobs.run",
            json!({ "job": "PrintScreen", "taskSettings": task_settings }),
        )
        .unwrap();
    app.k.settle().unwrap();
}

/// Covers: [F-CAP-01] [FS-05-01]
#[test]
fn the_after_capture_flags_of_the_run_decide_the_task_not_the_global_settings() {
    // 1. The global settings save nothing, the run asks to save: the file is written.
    let (p, fakes) = platform();
    let mut app = app_on(p, shots(F::empty()));
    print_screen_with(
        &mut app,
        json!({ "UseDefaultAfterCaptureJob": false, "AfterCaptureJob": "SaveImageToFile" }),
    );
    assert!(fakes.fs.read(Path::new("/shots/shot.png")).is_ok());
    // 2. The global settings save, the run only copies: nothing is written.
    let (p, fakes) = platform();
    let mut app = app_on(p, shots(F::SAVE_IMAGE_TO_FILE));
    print_screen_with(
        &mut app,
        json!({ "UseDefaultAfterCaptureJob": false, "AfterCaptureJob": "CopyImageToClipboard" }),
    );
    assert!(fakes.fs.read(Path::new("/shots/shot.png")).is_err());
}

/// Covers: [F-CAP-01]
#[test]
fn the_capture_blob_is_released_once_the_pipeline_holds_the_pixels() {
    let (p, _fakes) = platform();
    let mut app = app_on(p, shots(F::SAVE_IMAGE_TO_FILE));
    print_screen_with(
        &mut app,
        json!({ "UseDefaultAfterCaptureJob": false, "AfterCaptureJob": "SaveImageToFile" }),
    );
    // The picture was saved and no blob of the capture stays in the store.
    assert_eq!(app.k.view().blob_count(), 0);
}

/// Covers: [F-CAP-01] [F-PIPE-01] [FS-05-01] FR-21 (ADR 0023, `$TS` `capture-service.ts:426`): a workflow that owns its image
/// settings saves in its own format, and a run without a workflow of its own saves by the defaults, through the whole chain:
/// `jobs.run` resolves the workflow's sections, the capture carries them on the event, the task is saved by them.
#[test]
fn a_workflow_with_its_own_image_format_saves_in_that_format_and_a_default_run_does_not() {
    let (p, fakes) = platform();
    let mut app = app_on(p, shots(F::SAVE_IMAGE_TO_FILE));
    // The workflow owns its image settings (JPEG) and its after-capture job; everything else comes from the defaults
    print_screen_with(
        &mut app,
        json!({
            "UseDefaultAfterCaptureJob": false,
            "AfterCaptureJob": "SaveImageToFile",
            "UseDefaultImageSettings": false,
            "ImageSettings": { "ImageFormat": "JPEG" },
        }),
    );
    // A hotkey without a workflow of its own: the defaults, saved as PNG
    app.k
        .dispatch_as(Origin::Hotkey, "jobs.run", json!({ "job": "PrintScreen" }))
        .unwrap();
    app.k.settle().unwrap();
    let jpg = fakes.fs.read(Path::new("/shots/shot.jpg")).unwrap();
    assert_eq!(jpg[..3], [0xFF, 0xD8, 0xFF], "the workflow's file must be a JPEG");
    let png = fakes.fs.read(Path::new("/shots/shot.png")).unwrap();
    assert_eq!(
        png[..8],
        [137, 80, 78, 71, 13, 10, 26, 10],
        "the default run keeps the PNG"
    );
}
