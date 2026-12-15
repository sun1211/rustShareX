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

/// Sets the Actions list of the default task settings (the programs `Run action` offers).
fn set_actions(client: &mut sx_e2e_client::Client, programs: &serde_json::Value) -> Result<(), String> {
    trigger_job(
        client,
        "settings.set",
        json!({ "section": "application", "path": "DefaultTaskSettings.ExternalPrograms", "value": programs }),
    )
    .map(|_| ())
}

/// Uploads `file` through the main window's job and returns the id of its tile, once the tile is drawn.
fn upload_tile(s: &mut sx_e2e_client::session::Session, file: &std::path::Path) -> Result<String, String> {
    // The mock host accepts the upload with a link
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
    trigger_job(
        &mut s.client,
        "jobs.run",
        json!({ "job": "FileUpload", "file": file.to_string_lossy(), "mainWindow": true }),
    )?;
    when_idle(&mut s.client)?;
    // The newest task is this upload
    let id = wait_for(std::time::Duration::from_secs(15), "the task", || {
        tasks_of(&mut s.client)
            .ok()?
            .last()
            .and_then(|t| t["id"].as_u64())
            .map(|n| n.to_string())
    })?;
    wait_node(&mut s.client, &format!("s-main-tile-{id}"))?;
    Ok(id)
}

/// Covers: [F-TASK-27][S-SHELL-01] the task menu's Run action submenu lists the Actions list and runs the chosen program on the task's file
/// Ported: $TS task-actions-service.ts `run-action:N` (the program runs on the first task's file, whatever its own switch says)
#[test]
fn the_run_action_submenu_lists_the_actions_and_runs_the_chosen_program_on_the_file() {
    run_test(&UPLOAD_APP, &upload_options(), "cov_d_main_window", "run action", |s| {
        when_idle(&mut s.client)?;
        // 1. One program that copies the file to a `.dat` beside it; its own switch is off, the menu runs it anyway
        set_actions(
            &mut s.client,
            &json!([{
                "IsActive": false, "Name": "Copy to dat", "Path": "/bin/cp", "Args": "\"%input\" \"%output\"",
                "OutputExtension": "dat", "Extensions": "", "HiddenWindow": true, "DeleteInputFile": false
            }]),
        )?;
        let note = s.personal_folder.join("note.txt");
        std::fs::write(&note, "run-action payload").map_err(|e| e.to_string())?;
        let id = upload_tile(s, &note)?;
        // 2. The tile's menu offers Run action with the program's name
        click_node(&mut s.client, &format!("s-main-tile-{id}"), "right", &[])?;
        wait_node(&mut s.client, "s-main-task-menu")?;
        click_node(&mut s.client, "s-main-menu-run-action", "left", &[])?;
        let tree = wait_node(&mut s.client, "s-main-menu-run-action-0")?;
        assert!(texts_in(&tree).iter().any(|t| t == "Copy to dat"), "{:?}", texts_in(&tree));
        // 3. Choosing it runs the program on the file and closes the menu
        click_node(&mut s.client, "s-main-menu-run-action-0", "left", &[])?;
        let made = s.personal_folder.join("note.dat");
        wait_for(std::time::Duration::from_secs(15), "the program's output", || made.exists().then_some(()))?;
        assert_eq!(std::fs::read_to_string(&made).map_err(|e| e.to_string())?, "run-action payload");
        wait_no_node(&mut s.client, "s-main-task-menu")?;
        // 4. With no program in the list the menu has no Run action
        set_actions(&mut s.client, &json!([]))?;
        when_idle(&mut s.client)?;
        click_node(&mut s.client, &format!("s-main-tile-{id}"), "right", &[])?;
        let tree = wait_node(&mut s.client, "s-main-task-menu")?;
        assert!(node_in(&tree, "s-main-menu-run-action").is_none(), "Run action listed without a program");
        s.client.call("ui.click", json!({ "x": 5, "y": 5 }))?;
        wait_no_node(&mut s.client, "s-main-task-menu")?;
        Ok(())
    })
    .unwrap();
}

/// The app of the accent case: it changes the accent, so no other case shares it.
static ACCENT_APP: FileSession = OnceLock::new();

/// How many pixels of the main window's screenshot lie within 3 per channel of `rgb`.
fn pixels_near(s: &mut sx_e2e_client::session::Session, rgb: [u8; 3]) -> Result<usize, String> {
    let image = sx_e2e_client::png::decode_png(&s.client.screenshot("main")?)?;
    // Four bytes per pixel; the alpha is not compared
    Ok(image
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|px| px.iter().zip(rgb).all(|(have, want)| have.abs_diff(want) <= 3))
        .count())
}

/// Covers: [F-THEME-01][S-SHELL-01] the accent colour of the theme options colours the title bar logo; a value that is no colour brings the default back
/// Ported: $TS renderer/theme.ts `resolveThemeSettings` (accent = `AccentColorHex`, default `#09AAFF`)
#[test]
fn the_accent_colour_of_the_theme_options_colours_the_title_bar_logo() {
    run_test(&ACCENT_APP, &options(), "cov_d_main_window", "accent", |s| {
        when_idle(&mut s.client)?;
        let pink = [0xE9, 0x1E, 0x63];
        // 1. The default accent is blue: nothing of the pink is drawn yet
        assert_eq!(pixels_near(s, pink)?, 0, "pink before the choice");
        // 2. The choice colours the logo (an 18 point square of the accent) without a restart
        sx_e2e_client::editor::set_setting(&mut s.client, "ThemeOptions.AccentColorHex", json!("#E91E63"))?;
        wait_for(
            std::time::Duration::from_secs(15),
            "the logo in the chosen accent",
            || pixels_near(s, pink).ok().filter(|n| *n >= 60),
        )?;
        // 3. A value that is no colour gives the default accent back
        sx_e2e_client::editor::set_setting(
            &mut s.client,
            "ThemeOptions.AccentColorHex",
            json!("not a colour"),
        )?;
        wait_for(
            std::time::Duration::from_secs(15),
            "the default accent back",
            || (pixels_near(s, pink).ok()? == 0).then_some(()),
        )?;
        Ok(())
    })
    .unwrap();
}
