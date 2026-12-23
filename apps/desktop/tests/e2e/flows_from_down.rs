//! End-to-end flows that cross a teardown of the UI stack (plan v7 card I7-02; v6 B9).
//!
//! Spec: card I7-02: "hotkey → grab → save → upload (fake server) → toast → history; teardown mid-pipeline loses nothing" and
//! `flows_from_down::a_capture_survives_a_teardown_mid_pipeline` ("file bytes equal, history row present"); RQ-20 is absolute: a
//! capture is never lost because the UI went down. The case needs the own host (`--features host-own`), the only host whose UI
//! stack can go Down. Run: `cargo xtask e2e --host own --suite flows_from_down`.
#![cfg(all(feature = "e2e", feature = "host-own"))]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::session::{FileSession, SessionOptions};

static APP: FileSession = OnceLock::new();

/// A silent tray start on the one-display fixture screen, provider hosts answered by the mock host, and a linger of 0 so the stack
/// goes Down the moment the last window closes.
fn options() -> SessionOptions {
    let layout = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/display-layouts/single")
        .canonicalize()
        .expect("the fixture folder exists");
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        args: vec!["-silent".to_owned()],
        env: vec![
            (
                "SHAREX_E2E_FAKE_CAPTURE".to_owned(),
                layout.to_string_lossy().into_owned(),
            ),
            ("SHAREX_UI_LINGER_MS".to_owned(), "0".to_owned()),
        ],
        seed: vec![(
            "ApplicationConfig.json".to_owned(),
            r#"{"ShowTray": true, "FirstTimeMinimizeToTray": false}"#.to_owned(),
        )],
        mock_providers: true,
        busy_windows: vec!["main".to_owned()],
        ..SessionOptions::default()
    }
}

/// The state `ui.state` reports now.
fn ui_state(s: &mut sx_e2e_client::session::Session) -> Result<String, String> {
    let answer = s.client.call("ui.state", serde_json::json!({}))?;
    answer["state"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| format!("`ui.state` answered {answer}"))
}

/// Waits until `ui.state` says `want`.
fn wait_state(s: &mut sx_e2e_client::session::Session, want: &str, within: Duration) -> Result<(), String> {
    sx_e2e_client::harness::wait_for(within, &format!("the UI state `{want}`"), || {
        (ui_state(s).ok()? == want).then_some(())
    })
}

/// Covers: [I7-02] [RQ-20] [RQ-14] a capture that is saved and uploaded is not lost when the UI stack goes Down in the middle of
/// the pipeline: the upload is in flight when the last window closes, the stack goes Down, the reply arrives, and then the saved file
/// is the one the server received, the clipboard holds the URL of the reply and the history has its row.
#[test]
fn a_capture_survives_a_teardown_mid_pipeline() {
    use serde_json::json;
    use sx_e2e_client::harness::{trigger_job, wait_for, when_idle};
    use sx_e2e_client::pipeline::{configure_pipeline, read_clipboard, saved_names, start_capture};
    use sx_e2e_client::session::run_test;
    run_test(&APP, &options(), "flows_from_down", "mid-pipeline", |s| {
        when_idle(&mut s.client)?;
        wait_state(s, "down", Duration::from_secs(10))?;
        // 1. A custom uploader that posts to the mock host, the image destination that names it, and the copy-URL task
        let url = s.server.url();
        let uploader = json!({
            "Version": "21.0.0", "Name": "Mock host", "DestinationType": "ImageUploader",
            "RequestMethod": "POST", "RequestURL": format!("{url}/upload"), "Body": "MultipartFormData",
            "FileFormName": "file", "URL": "{json:link}",
        });
        sx_e2e_client::custom_uploaders::seed_library(&mut s.client, &[uploader])?;
        configure_pipeline(&mut s.client, &s.personal_folder, &json!({ "namePattern": "shot" }))?;
        trigger_job(
            &mut s.client,
            "settings.set",
            json!({ "section": "application", "path": "DefaultTaskSettings.ImageDestination", "value": "CustomImageUploader" }),
        )?;
        trigger_job(
            &mut s.client,
            "tasks.configure_upload",
            json!({ "afterUpload": 8, "maxUploadFailRetry": 0 }),
        )?;
        // The reply comes four seconds after the request: the upload is in flight for that long
        s.server.reply(
            "/upload",
            sx_e2e_client::mock_http::MockReply {
                body: br#"{"link":"https://mock.test/survived"}"#.to_vec(),
                delay: Some(Duration::from_secs(4)),
                ..Default::default()
            },
        );
        // 2. The main window is open, so the stack is Up
        s.client.call("tray.click", json!({ "button": "double-click" }))?;
        wait_state(s, "up", Duration::from_secs(10))?;
        // 3. The capture is saved and uploaded; the request reaches the mock host and waits there for its reply
        start_capture(&mut s.client, "SaveImageToFile, UploadImageToHost, CopyURLToClipboard")?;
        wait_for(Duration::from_secs(20), "the upload request", || {
            s.server
                .received()
                .iter()
                .any(|r| r.url.starts_with("/upload"))
                .then_some(())
        })?;
        // 4. The last window closes while the reply is pending: the stack goes Down under the running upload
        s.client.call("window.close", json!({}))?;
        wait_state(s, "down", Duration::from_secs(3))?;
        // The reply has not come yet, so the URL is not on the clipboard: the teardown really was mid-pipeline
        let early = read_clipboard(&mut s.client)?.text.unwrap_or_default();
        // A URL already there would mean the upload ended before the teardown
        if early.contains("mock.test") {
            return Err(format!("the upload had ended before the stack went Down: `{early}`"));
        }
        // 5. The reply arrives while Down: the task ends and copies the URL
        wait_for(Duration::from_secs(20), "the URL on the clipboard", || {
            let text = read_clipboard(&mut s.client).ok()?.text?;
            text.contains("https://mock.test/survived").then_some(())
        })?;
        // 6. The saved file is the one the server received
        let personal = s.personal_folder.clone();
        let names = saved_names(&personal);
        // One capture, one file
        if names.len() != 1 {
            return Err(format!("{} files were saved: {names:?}", names.len()));
        }
        let saved = std::fs::read(sx_e2e_client::harness::screenshot_files(&personal)[0].clone())
            .map_err(|e| e.to_string())?;
        let body = s
            .server
            .received()
            .into_iter()
            .find(|r| r.url.starts_with("/upload"))
            .ok_or("the mock host has no upload request")?
            .body;
        // The multipart body carries the file bytes unchanged
        if !body.windows(saved.len()).any(|window| window == saved.as_slice()) {
            return Err(format!(
                "the uploaded body ({} bytes) does not hold the saved file ({} bytes)",
                body.len(),
                saved.len()
            ));
        }
        // 7. The history has its row
        wait_for(Duration::from_secs(10), "the history row", || {
            let state = s.client.call("state.inspect", json!({})).ok()?;
            state["slices"]["sx_feature_history::state::HistoryState"]["added"]
                .as_u64()
                .filter(|added| *added >= 1)
        })?;
        Ok(())
    })
    .unwrap();
}
