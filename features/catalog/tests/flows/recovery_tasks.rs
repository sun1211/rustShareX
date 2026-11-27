//! Persist-before-risk across tasks and recovery: the capture is on disk before a risky step, and the user can restore it.

use crate::common::{PERSONAL, app_on, platform, shots, solid};
use serde_json::json;
use std::path::Path;
use sx_contracts::flags::AfterCaptureTasks as F;
use sx_contracts::origin::Origin;
use sx_feature_recovery::RecoveryState;
use sx_platform::fs::FileSystem;

/// Covers: [FS-07-03]
#[test]
fn a_failed_upload_leaves_the_capture_in_the_recovery_folder_and_it_can_be_restored() {
    let (p, fakes) = platform();
    let folder = format!("{PERSONAL}/Recovery");
    let mut settings = shots(F::UPLOAD_IMAGE_TO_HOST);
    // The pipeline writes where the recovery feature looks
    settings.recovery_dir = folder.clone();
    let mut app = app_on(p, settings);
    app.capture(1, solid(8, 8));
    // The risky upload could not have run before the persist step: one recovery copy is on disk
    let files = fakes.fs.list(Path::new(&folder)).unwrap();
    assert_eq!(files.len(), 1, "{files:?}");
    // The recovery feature offers that file
    app.k.dispatch_as(Origin::Ui, "recovery.scan", json!({})).unwrap();
    app.k.settle().unwrap();
    let state = app.k.view().get::<RecoveryState>().unwrap().clone();
    assert_eq!(state.available, 1, "{state:?}");
    let name = state.files[0].name.clone();
    // Restoring starts a task from the file (a new row in the task list)
    app.k
        .dispatch_as(Origin::Ui, "recovery.restore", json!({ "name": name }))
        .unwrap();
    app.k.settle().unwrap();
    let total = app.k.view().inspect()["slices"]["sx_feature_tasks::state::TasksState"]["total"].as_u64();
    assert!(total >= Some(2), "{total:?}");
}

/// Covers: [FS-07-03]
#[test]
fn a_name_that_was_never_offered_is_not_restored() {
    let (p, _fakes) = platform();
    let mut app = app_on(p, shots(F::SAVE_IMAGE_TO_FILE));
    // No scan happened, so no file was offered
    let r = app
        .k
        .dispatch_as(Origin::Ui, "recovery.restore", json!({ "name": "capture-1.png" }));
    assert!(r.is_err());
}
