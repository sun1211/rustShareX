//! Port of `$TS` `apps/desktop/e2e/cov-d-main-window.test.ts` (S-SHELL-01, F-UI-01): title bar, empty state and tiles.
//!
//! The title bar and the empty state run against the real window, and so does the video tile: a file named `clip.mp4`
//! goes through the FileUpload job to the (mock) host and its tile carries the play badge and the task menu. The
//! running upload's progress bar needs a held upload (`delayMs` of the mock host, B-33) and has no test yet; it is
//! listed in `E2E-REPORT.md` with its `$TS` name.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::sync::OnceLock;
use sx_e2e_client::harness::{trigger_job, wait_for, when_idle};
use sx_e2e_client::main_window::{click_node, node_in, tasks_of, wait_no_node, wait_node};
use sx_e2e_client::mock_http::MockReply;
use sx_e2e_client::screens::{test_ids_in, texts_in};
use sx_e2e_client::session::{FileSession, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

static UPLOAD_APP: FileSession = OnceLock::new();

/// The app with a custom file uploader on the provider mock (the `useFileUploader` of the `$TS` suite).
fn upload_options() -> SessionOptions {
    let list = json!([{
        "Version": "17.0.0", "Name": "Files", "DestinationType": "FileUploader",
        "RequestMethod": "POST", "RequestURL": "https://uploads.example.test/file",
        "Body": "MultipartFormData", "FileFormName": "file", "URL": "{json:link}"
    }]);
    let document = json!({ "CustomUploadersList": list, "CustomFileUploaderSelected": 0 });
    SessionOptions {
        seed: vec![("UploadersConfig.json".to_owned(), document.to_string())],
        mock_providers: true,
        ..options()
    }
}

/// The app launch of this file.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// Covers: [S-SHELL-01][F-UI-01] shows the title bar with the app name and, with no tasks, the configured hotkeys as tips (per-hotkey rows: B-18)
#[test]
fn shows_the_title_bar_with_the_app_name_and_with_no_tasks_the_configured_hotkeys_as_tips() {
    run_test(&APP, &options(), "cov_d_main_window", "title bar", |s| {
        when_idle(&mut s.client)?;
        let tree = s.client.inspect("main")?;
        let ids = test_ids_in(&tree);
        // 1. The title bar carries the app name exactly once
        assert_eq!(ids.iter().filter(|id| *id == "s-main-title").count(), 1);
        assert!(texts_in(&tree).iter().any(|t| t == "ShareX"));
        // 2. The empty state is drawn with its hint, and there is no thumbnail grid
        assert!(ids.contains(&"s-main-empty".to_owned()), "{ids:?}");
        assert!(texts_in(&tree).iter().any(|t| t.contains("Use a hotkey")));
        assert!(!ids.contains(&"s-main-grid".to_owned()));
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SHELL-01][F-UI-01] a video file's tile has the play badge, and its right click opens the task menu
#[test]
fn a_video_file_s_tile_has_the_play_badge_and_its_right_click_opens_the_task_menu() {
    run_test(
        &UPLOAD_APP,
        &upload_options(),
        "cov_d_main_window",
        "video tile",
        |s| {
            when_idle(&mut s.client)?;
            s.server.reply(
                "POST /__host/uploads.example.test/file",
                MockReply {
                    body: br#"{"link":"https://cdn.example.test/out/file"}"#.to_vec(),
                    ..MockReply::default()
                },
            );
            trigger_job(
                &mut s.client,
                "tasks.configure_upload",
                json!({ "fileDestination": "CustomFileUploader", "afterUpload": 0 }),
            )?;
            // 1. A video by extension
            let input = s.personal_folder.join("clip.mp4");
            std::fs::write(&input, "not really a video, only the extension counts")
                .map_err(|e| e.to_string())?;
            trigger_job(
                &mut s.client,
                "jobs.run",
                json!({ "job": "FileUpload", "file": input.to_string_lossy(), "mainWindow": true }),
            )?;
            when_idle(&mut s.client)?;
            let id = wait_for(std::time::Duration::from_secs(15), "the video task", || {
                tasks_of(&mut s.client)
                    .ok()?
                    .last()
                    .and_then(|t| t["id"].as_u64())
                    .map(|n| n.to_string())
            })?;
            wait_node(&mut s.client, &format!("s-main-tile-{id}"))?;
            // 2. Only the video tile carries the badge
            let tree = s.client.inspect("main")?;
            assert!(node_in(&tree, &format!("s-main-tile-play-{id}")).is_some());
            // 3. The context menu lists the task's actions; a click elsewhere closes it
            click_node(&mut s.client, &format!("s-main-tile-{id}"), "right", &[])?;
            let tree = wait_node(&mut s.client, "s-main-task-menu")?;
            let rows = tree["nodes"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|n| n["id"].as_str().is_some_and(|i| i.starts_with("s-main-menu-")))
                .count();
            assert!(rows > 3, "{rows} rows");
            assert!(node_in(&tree, "s-main-menu-copy").is_some());
            s.client.call("ui.click", json!({ "x": 5, "y": 5 }))?;
            wait_no_node(&mut s.client, "s-main-task-menu")?;
            Ok(())
        },
    )
    .unwrap();
}
