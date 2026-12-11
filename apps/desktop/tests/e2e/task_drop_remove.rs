//! Port of `$TS` `task-drop-remove.test.ts` (plan B-15, card R5-19): drop on the main window, removing a task and the
//! task states. The two upload cases run against the mock host (`SHAREX_E2E_UPLOAD_SERVER`, C5), which holds a request with
//! `MockReply::delay`. The drop case stays ignored (no test, a row in `E2E-REPORT.md`): the main window reads dropped file paths
//! only (`grid.rs` `dropped_files`) and the control channel's `ui.dropFiles` carries paths only, while the `$TS` case drops text
//! and a picture without a file path (R7-13).
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{wait_for, when_idle};
use sx_e2e_client::main_window::{center_of, tasks_of, wait_no_node, wait_node};
use sx_e2e_client::mock_http::MockReply;
use sx_e2e_client::service_hosts::set_application;
use sx_e2e_client::session::{FileSession, Session};
use sx_e2e_client::upload_suites::{Checks, run_upload_case, trigger_job_on_file, use_mock_uploader};

static APP: FileSession = OnceLock::new();

/// Runs one case after `$TS` `beforeEach`: the mock host takes every data type and nothing but the upload happens after it.
fn run(test: &str, body: impl FnOnce(&mut Session) -> Result<(), String>) {
    run_upload_case(
        &APP,
        env!("CARGO_BIN_EXE_sharex-desktop"),
        true,
        "task_drop_remove",
        test,
        |s| {
            // 1. The mock host is the destination of every data type
            when_idle(&mut s.client)?;
            use_mock_uploader(&mut s.client, &s.server)?;
            // 2. No warning or window in the way, and no after-upload task
            set_application(
                &mut s.client,
                &[
                    ("DisableUpload", json!(false)),
                    ("ShowLargeFileSizeWarning", json!(0)),
                    ("ShowMultiUploadWarning", json!(false)),
                    ("ShowClipboardContentViewer", json!(false)),
                    ("DefaultTaskSettings.AfterCaptureJob", json!("UploadImageToHost")),
                    ("DefaultTaskSettings.AfterUploadJob", json!("None")),
                ],
            )?;
            body(s)
        },
    )
    .unwrap();
}

/// A text file in a folder of its own, a request of the host held for `hold`, and the upload of the file started; returns the id of
/// the task once it runs (`$TS` `waitFor(... status === "Working")`).
fn start_held_upload(s: &mut Session, folder: &str, name: &str, hold: Duration) -> Result<String, String> {
    let dir = s.personal_folder.join(folder);
    std::fs::create_dir_all(&dir).expect("the input folder");
    let file = dir.join(name);
    std::fs::write(&file, name).expect("the input file");
    // The host answers with the link after `hold`, so the task stays running meanwhile
    let link = json!({ "link": format!("{}/i/{name}.png", s.server.url()) }).to_string();
    s.server.reply(
        "POST /upload",
        MockReply {
            body: link.into_bytes(),
            delay: Some(hold),
            ..MockReply::default()
        },
    );
    trigger_job_on_file(&mut s.client, "FileUpload", &file)?;
    let task = wait_for(Duration::from_secs(15), "a running task", || {
        tasks_of(&mut s.client)
            .ok()?
            .into_iter()
            .find(|t| t["phase"] == "running")
    })?;
    Ok(task["id"].to_string())
}

/// Clicks the middle of the tile `tile` with the left button. The click is not followed by a settle: the app is busy (a job runs) for
/// as long as the held upload does, which is the state the case needs.
fn click_tile(s: &mut Session, tile: &str) -> Result<(), String> {
    let (x, y) = center_of(&s.client.inspect("main")?, tile)?;
    s.client
        .call(
            "ui.click",
            json!({ "viewport": "main", "x": x, "y": y, "button": "left" }),
        )
        .map(|_| ())
}

/// Covers: [FS-07-10] delete on a working tile stops its upload and takes it off the list
/// Ported: $TS task-drop-remove.test.ts:56
#[test]
fn delete_on_a_working_tile_stops_its_upload_and_takes_it_off_the_list() {
    run("remove", |s| {
        // 1. The host holds the request so the task stays running
        let id = start_held_upload(s, "remove-input", "slow.txt", Duration::from_secs(20))?;
        // 2. Select the tile and press Delete
        let tile = format!("s-main-tile-{id}");
        wait_node(&mut s.client, &tile)?;
        click_tile(s, &tile)?;
        s.client
            .call("ui.key", json!({ "viewport": "main", "key": "Delete" }))?;
        // 3. The tile is gone and the queue is idle long before the held request would have answered
        wait_no_node(&mut s.client, &tile)?;
        when_idle(&mut s.client)?;
        let still_listed = tasks_of(&mut s.client)?.iter().any(|t| is_task(t, &id));
        assert!(!still_listed, "the task {id} is still in the list");
        Ok(())
    });
}

/// Whether the row `row` is the task `id` (the id is a number in the row and the text of that number here).
fn is_task(row: &Value, id: &str) -> bool {
    // A row without a numeric id is no task of the list
    row["id"].as_u64().is_some_and(|n| n.to_string() == id)
}

/// The row of the task `id` in the task list.
fn row_of(s: &mut Session, id: &str) -> Result<Value, String> {
    tasks_of(&mut s.client)?
        .into_iter()
        .find(|t| is_task(t, id))
        .ok_or_else(|| format!("no row for the task {id}"))
}

/// Covers: [F-TASK-01] a task is working with its status text in the tile tooltip while the host holds the upload, then completed
/// Ported: $TS task-drop-remove.test.ts:77
/// NOT VERIFIED: the tooltip as drawn (an egui hover tooltip does not show in the window's tree, tried by hovering the tile for
/// 3 s: only the tile's title labels were there); the case reads the row the tooltip is built from instead (`tile_tooltip` joins
/// the file name, `statusText` and `url` of the row, dropping empty lines)
#[test]
fn a_task_is_working_with_its_status_text_in_the_tile_tooltip_then_completed() {
    run("states", |s| {
        // 1. The host answers after a moment so the working state can be read
        let id = start_held_upload(s, "state-input", "state.txt", Duration::from_secs(3))?;
        wait_node(&mut s.client, &format!("s-main-tile-{id}"))?;
        let mut checks = Checks::default();
        // 2. While it uploads the task is running and its row holds the file name and a status line (the tooltip's first two lines)
        let running = row_of(s, &id)?;
        checks.eq("the phase", running["phase"].clone(), json!("running"));
        checks.eq("the file name", running["name"].clone(), json!("state.txt"));
        checks.is(
            "a status line",
            running["statusText"]
                .as_str()
                .is_some_and(|text| !text.is_empty()),
            || format!("the row is {running}"),
        );
        // 3. When the host answers the task is completed and its row ends with the link (the tooltip's last line)
        when_idle(&mut s.client)?;
        wait_for(Duration::from_secs(10), "a completed task", || {
            (row_of(s, &id).ok()?["phase"] == "completed").then_some(())
        })?;
        let done = row_of(s, &id)?;
        checks.eq(
            "the link",
            done["url"].clone(),
            json!(format!("{}/i/state.txt.png", s.server.url())),
        );
        checks.finish();
        Ok(())
    });
}
