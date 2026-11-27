//! Hotkey settings window list states (plan B-20, card R5-17; `$TS` `cov-c-hotkeys.test.ts`): the job menu of a row, the
//! custom-settings marker, the Reset… confirmation and the empty list.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::sync::OnceLock;
use sx_e2e_client::harness::wait_for;
use sx_e2e_client::hotkeys::{
    click, has, open_hotkeys, pick_job, reset_to_defaults, row_count, wait_rows, wait_saved,
};
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

/// The app launch of this file.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// Opens the window on the default list, where only the first workflow has its own after-capture job (`$TS` seed).
fn start(s: &mut Session) -> Result<(), String> {
    open_hotkeys(s)?;
    reset_to_defaults(s)?;
    // 1. The seed of the `$TS` case: workflow 0 keeps its own after-capture job
    let export = s.client.call(
        "engine.execute",
        json!({"id": "workflows.export", "params": null}),
    )?;
    let mut task = export["Hotkeys"][0]["TaskSettings"].clone();
    // 2. Defaults are exported as null (nothing to override): start from an object that only carries the job
    if !task.is_object() {
        task = json!({"Job": "PrintScreen"});
    }
    task["UseDefaultAfterCaptureJob"] = json!(false);
    s.client.call(
        "engine.execute",
        json!({"id": "workflows.set_task_settings", "params": {"index": 0, "taskSettings": task}}),
    )?;
    wait_for(
        std::time::Duration::from_secs(10),
        "the custom marker of row 0",
        || has(s, "s-hotkeys-custom-0").then_some(()),
    )
}

/// Covers: [S-SET-03][F-HK-09] the job menu opens from a row's task button and closes after a choice; an edited workflow carries the pencil marker
#[test]
fn the_job_menu_opens_from_a_row_and_an_edited_workflow_has_the_marker() {
    run_test(&APP, &options(), "cov_c_hotkeys", "job_menu", |s| {
        start(s)?;
        // 1. Only the workflow with its own settings has the marker
        assert!(has(s, "s-hotkeys-custom-0"));
        assert!(!has(s, "s-hotkeys-custom-1"));
        // 2. The task button opens the job menu under the row
        assert!(!has(s, "s-hotkeys-category-capture"));
        click(s, "s-hotkeys-job-1")?;
        assert!(has(s, "s-hotkeys-category-capture"));
        // 3. Choosing a category and a job closes the menu and the row shows the job
        click(s, "s-hotkeys-category-capture")?;
        click(s, "s-hotkeys-pick-printscreen")?;
        assert!(!has(s, "s-hotkeys-category-capture"));
        wait_saved(s, "PrintScreen saved on row 1", |list| {
            list[1]["TaskSettings"]["Job"] == "PrintScreen"
        })?;
        // 4. pick_job covers the whole path in one call as well
        pick_job(s, 1, "capture", "PrintScreen")?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SET-03][F-HK-09] Reset… asks first (Cancel keeps the list); removing every row shows the empty-list message
#[test]
fn reset_asks_first_and_an_empty_list_shows_its_message() {
    run_test(&APP, &options(), "cov_c_hotkeys", "reset_empty", |s| {
        start(s)?;
        let before = row_count(s);
        // 1. Reset… opens the confirmation dialog
        click(s, "s-hotkeys-reset")?;
        assert!(has(s, "s-hotkeys-reset-dialog"));
        // 2. Cancel closes it and changes nothing
        click(s, "s-hotkeys-reset-cancel")?;
        assert!(!has(s, "s-hotkeys-reset-dialog"));
        assert_eq!(row_count(s), before);
        // 3. Removing every workflow leaves the empty state
        assert!(!has(s, "s-hotkeys-empty"));
        // Remove rows one at a time until none are left
        for left in (1..=before).rev() {
            click(s, "s-hotkeys-row-0")?;
            click(s, "s-hotkeys-remove")?;
            wait_rows(s, left - 1)?;
        }
        assert!(has(s, "s-hotkeys-empty"));
        Ok(())
    })
    .unwrap();
}
