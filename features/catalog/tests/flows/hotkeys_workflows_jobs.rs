//! A workflow with a hotkey: the press goes through hotkeys → workflows → jobs → the feature that owns the job.

use crate::common::{app_on, platform, shots};
use serde_json::json;
use sx_contracts::flags::AfterCaptureTasks as F;
use sx_contracts::origin::Origin;
use sx_feature_jobs::JobsState;

/// Covers: [FS-03-01]
#[test]
fn a_pressed_workflow_hotkey_dispatches_its_job() {
    let (p, _fakes) = platform();
    let mut app = app_on(p, shots(F::SAVE_IMAGE_TO_FILE));
    // A workflow whose job has a real handler (the tasks feature stops all uploads)
    app.k
        .dispatch_as(Origin::Ui, "workflows.add", json!({ "job": "StopUploads" }))
        .unwrap();
    app.k
        .dispatch_as(
            Origin::Ui,
            "workflows.set_binding",
            json!({ "index": 0, "key": "F9", "ctrl": true, "shift": true }),
        )
        .unwrap();
    app.k.settle().unwrap();
    // The OS sink posts the press with the hotkey origin and the registration id
    app.k
        .dispatch_as(
            Origin::Hotkey,
            "hotkeys.press",
            json!({ "id": "workflow:0", "atMs": 5000 }),
        )
        .unwrap();
    app.k.settle().unwrap();
    let jobs = app.k.view().get::<JobsState>().unwrap().clone();
    // Exactly the bound job ran
    assert_eq!(jobs.dispatched, 1, "{jobs:?}");
}

/// Covers: [FS-03-01]
#[test]
fn a_press_of_an_unbound_workflow_runs_nothing() {
    let (p, _fakes) = platform();
    let mut app = app_on(p, shots(F::SAVE_IMAGE_TO_FILE));
    // No workflow 3 exists, so the press is stale
    app.k
        .dispatch_as(
            Origin::Hotkey,
            "hotkeys.press",
            json!({ "id": "workflow:3", "atMs": 5000 }),
        )
        .unwrap();
    app.k.settle().unwrap();
    assert_eq!(app.k.view().get::<JobsState>().unwrap().dispatched, 0);
}
