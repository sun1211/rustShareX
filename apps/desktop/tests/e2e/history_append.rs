//! E2E: what a finished capture writes to the history (flow 17 §1): the window it came from as tags, the HistoryCheckURL rule
//! and the sandbox that keeps the database from existing at all. Ported from `$TS apps/desktop/e2e/history-append.test.ts`.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{trigger_job, wait_for, when_idle};
use sx_e2e_client::main_window::{patch_application, tasks_of};
use sx_e2e_client::pipeline::configure_pipeline;
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};

#[path = "history_support.rs"]
mod history_support;
use history_support::{reseed, stored};

static APP: FileSession = OnceLock::new();

/// The window the fake desktop shows: one active editor window (`$TS` `FAKE_WINDOWS`).
const FAKE_WINDOWS: &str = r#"{"windows":[
  {"id":"101","title":"Notes - Editor","processName":"notes","bounds":{"x":20,"y":30,"width":120,"height":80}}],
  "active":"101"}"#;

/// A display-layout fixture folder of the repository.
fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/display-layouts")
        .join(name)
        .canonicalize()
        .expect("the fixture folder exists")
}

/// The app with the one-display screen and the fake window list; `args` are extra launch arguments.
fn options(args: &[&str]) -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        args: args.iter().map(|a| (*a).to_owned()).collect(),
        env: vec![
            (
                "SHAREX_E2E_FAKE_CAPTURE".to_owned(),
                fixture("single").to_string_lossy().into_owned(),
            ),
            ("SHAREX_E2E_FAKE_WINDOWS".to_owned(), FAKE_WINDOWS.to_owned()),
        ],
        ..SessionOptions::default()
    }
}

/// A local save, no upload: the only result is the file (`$TS` `beforeEach`).
fn save_only(s: &mut Session) -> Result<(), String> {
    when_idle(&mut s.client)?;
    let personal = s.personal_folder.clone();
    // The pipeline saves the file and does nothing else
    configure_pipeline(&mut s.client, &personal, &json!({}))?;
    patch_application(
        &mut s.client,
        &json!({ "DisableUpload": true, "HistorySaveTasks": true, "HistoryCheckURL": false }),
    )
}

/// Starts a capture job (`capture.active_window` or `capture.fullscreen`) with a save-only task, then waits for idle.
fn capture(s: &mut Session, job: &str) -> Result<(), String> {
    let settings = json!({ "UseDefaultAfterCaptureJob": false, "AfterCaptureJob": "SaveImageToFile" });
    trigger_job(&mut s.client, job, json!({ "settings": settings }))?;
    when_idle(&mut s.client)
}

/// Waits until the task list holds `count` tasks and all of them are completed.
fn completed(s: &mut Session, count: usize) -> Result<Vec<Value>, String> {
    wait_for(Duration::from_secs(15), "the completed tasks", || {
        let tasks = tasks_of(&mut s.client).ok()?;
        // Every task of the list has to be done, not only the newest
        (tasks.len() == count && tasks.iter().all(|t| t["phase"] == "completed")).then_some(tasks)
    })
}

/// The number of rows the history feature added since the app started (`HistoryState.added`).
fn added(s: &mut Session) -> u64 {
    let state = s.client.call("state.inspect", json!({})).unwrap_or(Value::Null);
    state["slices"]["sx_feature_history::state::HistoryState"]["added"]
        .as_u64()
        .unwrap_or(u64::MAX)
}

/// Covers: [FS-17-01][F-HIST-01][F-HIST-02] a window capture is appended with the window title and the process as tags
#[test]
fn a_window_capture_is_appended_with_the_window_title_and_the_process_as_tags() {
    run_test(&APP, &options(&[]), "history_append", "tags", |s| {
        reseed(s, &[]);
        save_only(s)?;
        // 1. A capture of the active window
        capture(s, "capture.active_window")?;
        // 2. The new row is an image whose tags name the window
        let rows = wait_for(Duration::from_secs(10), "a history row", || {
            let rows = stored(s);
            (rows.len() == 1).then_some(rows)
        })?;
        let item = &rows[0].item;
        assert_eq!(item.item_type, "Image");
        assert_eq!(
            item.tags.get("WindowTitle").cloned().flatten().as_deref(),
            Some("Notes - Editor")
        );
        assert_eq!(
            item.tags.get("ProcessName").cloned().flatten().as_deref(),
            Some("notes")
        );
        Ok(())
    })
    .unwrap();
}

/// Covers: [FS-17-01][F-HIST-01] HistoryCheckURL keeps a link-less capture out and turning it off lets it in
#[test]
fn history_check_url_keeps_a_link_less_capture_out_and_turning_it_off_lets_it_in() {
    run_test(&APP, &options(&[]), "history_append", "check_url", |s| {
        reseed(s, &[]);
        save_only(s)?;
        // 1. With the check on, a local file has no URL and is not recorded
        patch_application(&mut s.client, &json!({ "HistoryCheckURL": true }))?;
        // The task list is shared with the tests that ran before in this app, so the new task is counted on top of them
        let before = tasks_of(&mut s.client)?.len();
        capture(s, "capture.active_window")?;
        completed(s, before + 1)?;
        when_idle(&mut s.client)?;
        assert_eq!(
            stored(s).len(),
            0,
            "a link-less capture was recorded with HistoryCheckURL on"
        );
        // 2. With it off the same capture is recorded
        patch_application(&mut s.client, &json!({ "HistoryCheckURL": false }))?;
        capture(s, "capture.active_window")?;
        wait_for(Duration::from_secs(10), "a history row", || {
            (stored(s).len() == 1).then_some(())
        })?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [FS-17-01][F-HIST-01] -sandbox completes the task and never creates the database
#[test]
fn sandbox_completes_the_task_and_never_creates_the_database() {
    // 1. A sandbox launch of its own: its folder must stay free of History.db
    let mut s = Session::start(&options(&["-sandbox"])).unwrap();
    when_idle(&mut s.client).unwrap();
    let personal = s.personal_folder.clone();
    configure_pipeline(&mut s.client, &personal, &json!({})).unwrap();
    capture(&mut s, "capture.fullscreen").unwrap();
    // 2. The task ended, nothing was recorded and no database file exists
    let tasks = completed(&mut s, 1).unwrap();
    when_idle(&mut s.client).unwrap();
    let database_exists = personal.join("History.db").exists();
    // The sandbox keeps everything in its own scratch folder (`sharex-sandbox-<pid>`), which the app deletes when it quits
    let scratch = std::env::temp_dir().join(format!("sharex-sandbox-{}", s.pid()));
    let scratch_exists = scratch.is_dir();
    let scratch_database_exists = scratch.join("History.db").exists();
    let rows_added = added(&mut s);
    // Always close the extra app, then judge
    s.close();
    assert_eq!(tasks[0]["phase"], "completed");
    assert!(!database_exists, "History.db exists in the sandbox");
    // The scratch folder has to exist for its missing database to mean anything
    assert!(
        scratch_exists,
        "the sandbox scratch folder {scratch:?} does not exist"
    );
    assert!(
        !scratch_database_exists,
        "History.db exists in the sandbox scratch folder"
    );
    assert_eq!(rows_added, 0, "the sandbox recorded a row");
}
