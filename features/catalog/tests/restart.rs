//! Restart on the same disk (R4-13c, App. C §I4): what must survive a quit does, through the full catalog.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{PERSONAL, app_on, platform, restarted, shots, solid};
use serde_json::json;
use std::path::Path;
use std::time::Duration;
use sx_contracts::flags::AfterCaptureTasks as F;
use sx_contracts::origin::Origin;
use sx_feature_recovery::RecoveryState;
use sx_platform::history_db::HistoryFilter;

/// Covers: [F-SET-01] (port of the `$TS` e2e `settings-lifecycle`, logic half)
#[test]
fn a_setting_changed_before_quit_is_still_changed_after_restart() {
    let (p, _fakes) = platform();
    let mut app = app_on(p.clone(), shots(F::SAVE_IMAGE_TO_FILE));
    app.k.dispatch_as(Origin::Ui, "settings.load", json!({})).unwrap();
    app.k
        .dispatch_as(
            Origin::Ui,
            "settings.set",
            json!({ "section": "application", "path": "ShowTray", "value": false }),
        )
        .unwrap();
    // The debounce elapses, so the write happened before the quit
    app.k.advance(Duration::from_millis(600)).unwrap();
    drop(app);
    let mut again = app_on(restarted(&p), shots(F::SAVE_IMAGE_TO_FILE));
    let loaded = again
        .k
        .dispatch_as(Origin::Ui, "settings.load", json!({}))
        .unwrap();
    // The profile is not a first run, and the stored value is what a save writes back
    assert_eq!(loaded.output["firstRun"], false);
    again
        .k
        .dispatch_as(Origin::Ui, "settings.save", json!({ "kind": "application" }))
        .unwrap();
    again.k.settle().unwrap();
    let text = String::from_utf8(
        again
            .k
            .platform()
            .fs
            .read(Path::new("/test/ShareX/ApplicationConfig.json"))
            .unwrap(),
    )
    .unwrap();
    assert!(
        text.contains("\"ShowTray\": false") || text.contains("\"ShowTray\":false"),
        "{text}"
    );
}

/// Covers: [F-HIST-01] (port of the `$TS` e2e `history-append`, logic half)
#[test]
fn a_history_row_added_before_quit_is_listed_after_restart() {
    let (p, _fakes) = platform();
    let mut app = app_on(p.clone(), shots(F::SAVE_IMAGE_TO_FILE));
    app.k
        .dispatch_as(Origin::Ui, "tasks.configure", json!({ "historySaveTasks": true }))
        .unwrap();
    app.capture(1, solid(8, 8));
    drop(app);
    // The database is the platform's; the second kernel sees the same rows
    let again = app_on(restarted(&p), shots(F::SAVE_IMAGE_TO_FILE));
    let rows = again
        .k
        .platform()
        .history
        .query(&HistoryFilter::default())
        .unwrap();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].item.file_name, "shot.png");
}

/// Covers: [F-RECOVERY-01] (port of the `$TS` e2e `overlay-crash-recovery`, logic half)
#[test]
fn a_capture_cut_off_before_its_upload_is_offered_for_recovery_after_restart() {
    let (p, _fakes) = platform();
    let mut settings = shots(F::UPLOAD_IMAGE_TO_HOST);
    settings.recovery_dir = format!("{PERSONAL}/Recovery");
    let mut app = app_on(p.clone(), settings);
    app.capture(1, solid(8, 8));
    // The process dies here: nothing but the disk is carried over
    drop(app);
    let mut again = app_on(restarted(&p), shots(F::SAVE_IMAGE_TO_FILE));
    again
        .k
        .dispatch_as(Origin::Ui, "recovery.scan", json!({}))
        .unwrap();
    again.k.settle().unwrap();
    let state = again.k.view().get::<RecoveryState>().unwrap().clone();
    // The capture the user never got is on the list
    assert_eq!(state.available, 1, "{state:?}");
}
