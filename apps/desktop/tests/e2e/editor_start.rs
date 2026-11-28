//! The editor's start screen and New image dialog through the real app (S-ED-01, S-ED-03, F-ED-01, R6-04).
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::time::Duration;
use sx_e2e_client::harness::{trigger_job, wait_for};
use sx_e2e_client::screens::test_ids_in;
use sx_e2e_client::session::{Session, SessionOptions};

/// The app launch of this file.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// The ids the editor window draws now.
fn ids(s: &mut Session) -> Vec<String> {
    s.client
        .inspect("editor")
        .map(|t| test_ids_in(&t))
        .unwrap_or_default()
}

/// Clicks the widget with `id` in the editor window.
fn click(s: &mut Session, id: &str) -> Result<(), String> {
    // A focused text box blinks its caret, so the window never settles; the caller waits for the result it expects
    s.client
        .call("ui.clickId", json!({ "id": id, "viewport": "editor" }))
        .map(|_| ())
}

/// Waits until the editor draws `id`.
fn wait_id(s: &mut Session, id: &str) -> Result<(), String> {
    wait_for(Duration::from_secs(15), id, || {
        ids(s).iter().any(|i| i == id).then_some(())
    })
}

/// Covers: [S-ED-01][F-ED-01] the ImageEditor job without a file shows the start screen entries; closing removes the window
#[test]
fn the_editor_job_without_a_file_shows_the_start_screen() {
    // Step of the scenario, checked against the real app
    let mut s = Session::start(&options()).unwrap();
    let outcome = (|| -> Result<(), String> {
        trigger_job(&mut s.client, "editor.open", json!({}))?;
        wait_id(&mut s, "editor-start-new")?;
        let shown = ids(&mut s);
        // Each step is checked in turn
        for id in [
            "editor-start-open",
            "editor-start-clipboard",
            "editor-start-url",
            "editor-start-exit",
        ] {
            assert!(shown.iter().any(|i| i == id), "{id} missing in {shown:?}");
        }
        trigger_job(&mut s.client, "editor.close", json!({}))?;
        wait_for(Duration::from_secs(10), "the editor closed", || {
            ids(&mut s).iter().all(|i| i != "editor-start-new").then_some(())
        })
    })();
    s.close();
    outcome.unwrap();
}

/// Covers: [S-ED-03][F-ED-01] New image on the start screen opens the size dialog
#[test]
fn new_image_opens_the_size_dialog() {
    // Step of the scenario, checked against the real app
    let mut s = Session::start(&options()).unwrap();
    let outcome = (|| -> Result<(), String> {
        trigger_job(&mut s.client, "editor.open", json!({}))?;
        wait_id(&mut s, "editor-start-new")?;
        click(&mut s, "editor-start-new")?;
        wait_id(&mut s, "editor-new-width")
    })();
    s.close();
    outcome.unwrap();
}

/// Covers: [F-ED-01] a file that is no picture is refused and opens nothing
#[test]
fn a_text_file_is_refused() {
    // Step of the scenario, checked against the real app
    let mut s = Session::start(&options()).unwrap();
    // The closure keeps the app closing even when an assertion panics
    #[allow(clippy::redundant_closure_call)]
    let outcome = (|| -> Result<(), String> {
        let notes = s.personal_folder.join("editor-source").join("notes.txt");
        std::fs::create_dir_all(notes.parent().expect("parent")).expect("folder");
        std::fs::write(&notes, "not a picture").expect("write");
        let refused = trigger_job(
            &mut s.client,
            "editor.open",
            json!({ "file": notes.to_string_lossy() }),
        );
        assert!(refused.is_err(), "a text file opened: {refused:?}");
        assert!(ids(&mut s).iter().all(|i| i != "editor-canvas"));
        Ok(())
    })();
    s.close();
    outcome.unwrap();
}
