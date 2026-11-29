//! Port of `$TS` `apps/desktop/e2e/shell-tray-menu.test.ts` (S-SHELL-04, S-NEW-05, F-UI-01/02/03/06/12/13/14).
//!
//! The tray menu is read through the `tray.menu` control method (the rows the OS tray shows now; separators have no
//! row, a checked entry has the check mark in its label) and chosen through `tray.pick`; the icon is read through
//! `tray.state` and clicked through `tray.click`. Covered: the entries and their order, the upload-disabled gating,
//! the checkbox and radio edits of the default task settings, the icon state (tooltip, white variant, progress), the
//! click actions and ShowTray. The macOS application menu and Dock menu, Recent items and the windows the commands
//! open have no test yet; they are listed in `E2E-REPORT.md` with their `$TS` names and what they need.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{trigger_job, wait_for, when_idle};
use sx_e2e_client::main_window::{node_in, patch_application};
use sx_e2e_client::mock_http::MockReply;
use sx_e2e_client::pipeline::{shell_log, start_capture};
use sx_e2e_client::session::{FileSession, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

/// The app launch of this file.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// The labels of a list of tray rows, without Fluent's isolation marks.
fn labels(rows: &Value) -> Vec<String> {
    rows.as_array()
        .expect("rows are an array")
        .iter()
        .map(|row| {
            row["label"]
                .as_str()
                .expect("row label")
                .chars()
                .filter(|c| !matches!(c, '\u{2068}' | '\u{2069}'))
                .collect()
        })
        .collect()
}

/// The row with this label among `rows`.
fn row<'a>(rows: &'a Value, label: &str) -> &'a Value {
    rows.as_array()
        .expect("rows are an array")
        .iter()
        .find(|r| r["label"].as_str() == Some(label))
        .unwrap_or_else(|| panic!("no row {label}"))
}

/// Covers: [F-UI-14][F-UI-02][F-UI-03][F-UI-06][F-HK-11][S-SHELL-04][F-UI-01][FS-19-01] the tray menu lists every entry of the design in order (Recent items, "..." labels and separators: see the report)
#[test]
fn f_ui_14_f_ui_02_f_ui_03_f_ui_06_f_hk_11_s_shell_04_o1_s_shell_04_n1_s_shell_04_m01_m21_the_tray_menu_lists_every_entry_of_the_design_in_order()
 {
    run_test(&APP, &options(), "shell_tray_menu", "menu", |s| {
        when_idle(&mut s.client)?;
        let menu = s.client.call("tray.menu", json!({}))?;
        let items = &menu["items"];
        // 1. Top level: the entries of the design in order (Restart as administrator is Windows-only)
        assert_eq!(
            labels(items),
            [
                "Capture",
                "Upload",
                "Workflows",
                "Tools",
                "After capture tasks",
                "After upload tasks",
                "Destinations",
                "Application settings...",
                "Task settings...",
                "Hotkey settings...",
                "Disable hotkeys",
                "Destination settings...",
                "Custom uploader settings...",
                "Screenshots folder...",
                "History...",
                "Image history...",
                "Actions toolbar",
                "Show ShareX",
                "Exit",
            ]
        );
        // 2. Capture ▸ ends with the cursor toggle and the delay radio list
        let capture = &row(items, "Capture")["children"];
        let names = labels(capture);
        assert_eq!(
            &names[names.len() - 2..],
            ["Show cursor", "Screenshot delay: 0s"],
            "{names:?}"
        );
        // 3. The delay list has one radio per delay, each with its seconds; the first is checked
        let delays = labels(&row(capture, "Screenshot delay: 0s")["children"]);
        assert_eq!(delays.len(), 6);
        assert!(delays[0].starts_with('\u{2713}'), "{delays:?}");
        assert!(
            delays.iter().all(|d| d.contains("Screenshot delay: ")),
            "{delays:?}"
        );
        // 4. Upload ▸ and Tools ▸ list their entries; Tools holds the five categories
        assert_eq!(
            labels(&row(items, "Upload")["children"]),
            [
                "Upload file",
                "Upload folder",
                "Upload from clipboard",
                "Upload text",
                "Upload from URL",
                "Drag and drop upload",
                "Shorten URL"
            ]
        );
        assert_eq!(
            labels(&row(items, "Tools")["children"]),
            ["Screen", "Images", "Video", "Data", "System"]
        );
        // 5. Every row is enabled with uploads allowed
        assert!(items.as_array().unwrap().iter().all(|r| r["enabled"] == true));
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SHELL-04][F-UI-01] a chosen row is queued like a native click (Show ShareX keeps the window; an unknown id is ignored)
#[test]
fn s_shell_04_m21_show_sharex_keeps_the_main_window_reachable() {
    run_test(&APP, &options(), "shell_tray_menu", "show", |s| {
        when_idle(&mut s.client)?;
        // 1. The Show row exists and choosing it, or an id nobody owns, does not break the window
        let menu = s.client.call("tray.menu", json!({}))?;
        let show = row(&menu["items"], "Show ShareX")["id"]
            .as_str()
            .unwrap()
            .to_owned();
        s.client.call("tray.pick", json!({ "id": show }))?;
        s.client.call("tray.pick", json!({ "id": "no-such-row" }))?;
        when_idle(&mut s.client)?;
        // 2. The main window still draws
        let tree = s.client.inspect("main")?;
        let ids = sx_e2e_client::screens::test_ids_in(&tree);
        assert!(ids.iter().any(|id| id == "s-main-root"), "{ids:?}");
        // 3. A pick without an id is an error, never a silent success
        assert!(s.client.call("tray.pick", json!({})).is_err());
        Ok(())
    })
    .unwrap();
}

/// The row with this id at any depth of the tray rows.
fn find_id<'a>(rows: &'a Value, id: &str) -> Option<&'a Value> {
    // Each row is the match or holds it deeper
    for row in rows.as_array()? {
        // This row is the one asked for
        if row["id"].as_str() == Some(id) {
            return Some(row);
        }
        // A submenu may hold the row
        if let Some(found) = find_id(&row["children"], id) {
            return Some(found);
        }
    }
    None
}

/// The tray rows now.
fn tray_rows(s: &mut sx_e2e_client::session::Session) -> Result<Value, String> {
    Ok(s.client.call("tray.menu", json!({}))?["items"].clone())
}

/// The label of the row `id` now, when it exists.
fn label_of(s: &mut sx_e2e_client::session::Session, id: &str) -> Option<String> {
    let rows = tray_rows(s).ok()?;
    find_id(&rows, id)?["label"].as_str().map(str::to_owned)
}

/// Covers: [FS-19-02][S-SHELL-04] with uploads disabled the upload entries are disabled, not removed
#[test]
fn fs_19_02_s_shell_04_s01_with_uploads_disabled_the_upload_entries_are_disabled_not_removed() {
    run_test(&APP, &options(), "shell_tray_menu", "upload disabled", |s| {
        when_idle(&mut s.client)?;
        patch_application(&mut s.client, &json!({ "DisableUpload": false }))?;
        patch_application(&mut s.client, &json!({ "DisableUpload": true }))?;
        // Upload, After upload tasks, the destination lists and their settings stay listed but greyed
        let gated = [
            "upload",
            "after-upload",
            "destinations",
            "window:destination-settings",
            "window:custom-uploader-settings",
        ];
        let rows = wait_for(Duration::from_secs(10), "upload disabled", || {
            let rows = tray_rows(s).ok()?;
            (find_id(&rows, "upload")?["enabled"] == false).then_some(rows)
        })?;
        // Each gated entry is still listed, and disabled
        for id in gated {
            let row = find_id(&rows, id).unwrap_or_else(|| panic!("{id} was removed"));
            assert_eq!(row["enabled"], false, "{id}");
        }
        // The upload-only after-capture flag is hidden, the others stay
        assert!(find_id(&rows, "after-capture:UploadImageToHost").is_none());
        assert!(find_id(&rows, "after-capture:SaveImageToFile").is_some());
        // Back on: the entries work again
        patch_application(&mut s.client, &json!({ "DisableUpload": false }))?;
        wait_for(Duration::from_secs(10), "upload enabled", || {
            let rows = tray_rows(s).ok()?;
            (find_id(&rows, "upload")?["enabled"] == true).then_some(())
        })?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-UI-06][S-SHELL-04] a checkbox and a destination radio change the default task settings
#[test]
fn f_ui_06_s_shell_04_m05_m07_a_checkbox_and_a_destination_radio_change_the_default_task_settings() {
    run_test(&APP, &options(), "shell_tray_menu", "checkbox and radio", |s| {
        when_idle(&mut s.client)?;
        let pin = "after-capture:PinToScreen";
        let checked = |label: &Option<String>| label.as_deref().is_some_and(|l| l.starts_with('\u{2713}'));
        // 1. Ticking "Pin to screen" adds the flag; the menu re-reads it checked, then unchecked again
        assert!(!checked(&label_of(s, pin)));
        s.client.call("tray.pick", json!({ "id": pin }))?;
        wait_for(Duration::from_secs(10), "flag checked", || {
            checked(&label_of(s, pin)).then_some(())
        })?;
        s.client.call("tray.pick", json!({ "id": pin }))?;
        wait_for(Duration::from_secs(10), "flag cleared", || {
            (!checked(&label_of(s, pin))).then_some(())
        })?;
        // 2. A text uploader radio becomes the checked one, and the default task settings name it
        let rows = tray_rows(s)?;
        let texts = find_id(&rows, "destinations:text").expect("the text uploader list")["children"].clone();
        let other = texts
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["enabled"] == true && !r["label"].as_str().unwrap_or("").starts_with('\u{2713}'))
            .expect("an unchecked text uploader");
        let id = other["id"].as_str().unwrap().to_owned();
        let name = id.rsplit(':').next().unwrap().to_owned();
        s.client.call("tray.pick", json!({ "id": id }))?;
        wait_for(Duration::from_secs(10), "radio checked", || {
            checked(&label_of(s, &id)).then_some(())
        })?;
        let personal = s.personal_folder.clone();
        wait_for(Duration::from_secs(10), "destination saved", || {
            let config = sx_e2e_client::harness::read_application_config(&personal).ok()??;
            (config["DefaultTaskSettings"]["TextDestination"] == name.as_str()).then_some(())
        })?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-UI-13][S-SHELL-04] left click runs TrayLeftClickAction, middle click TrayMiddleClickAction
#[test]
fn f_ui_13_s_shell_04_c02_left_click_runs_trayleftclickaction_middle_click_traymiddleclickaction() {
    run_test(&APP, &options(), "shell_tray_menu", "click actions", |s| {
        when_idle(&mut s.client)?;
        // 1. Left click without a double-click action runs at once: open the screenshots folder
        patch_application(
            &mut s.client,
            &json!({ "TrayLeftClickAction": "OpenScreenshotsFolder", "TrayLeftDoubleClickAction": "None", "TrayMiddleClickAction": "OpenHistory" }),
        )?;
        let click = s.client.call("tray.click", json!({ "button": "click" }))?;
        assert_eq!(click["delivered"], true);
        wait_for(Duration::from_secs(10), "left click action", || {
            shell_log(&mut s.client).ok()?.iter().any(|e| e.kind == "path").then_some(())
        })?;
        // 2. Middle click opens the history window
        s.client.call("tray.click", json!({ "button": "middle-click" }))?;
        wait_for(Duration::from_secs(10), "history window", || s.client.inspect("history").ok())?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SHELL-04] ShowTray off removes the icon; the main window stays reachable
#[test]
fn s_shell_04_p1_showtray_off_removes_the_icon_the_main_window_stays_reachable() {
    run_test(&APP, &options(), "shell_tray_menu", "show tray", |s| {
        when_idle(&mut s.client)?;
        patch_application(&mut s.client, &json!({ "ShowTray": true }))?;
        wait_for(Duration::from_secs(10), "tray shown", || {
            (s.client.call("tray.state", json!({})).ok()?["shown"] == true).then_some(())
        })?;
        patch_application(&mut s.client, &json!({ "ShowTray": false }))?;
        wait_for(Duration::from_secs(10), "tray hidden", || {
            (s.client.call("tray.state", json!({})).ok()?["shown"] == false).then_some(())
        })?;
        // A hidden icon gets no click, and the window is still there
        assert_eq!(
            s.client.call("tray.click", json!({ "button": "click" }))?["delivered"],
            false
        );
        let tree = s.client.inspect("main")?;
        assert!(node_in(&tree, "s-main-root").is_some());
        // Back on for the next test
        patch_application(&mut s.client, &json!({ "ShowTray": true }))?;
        Ok(())
    })
    .unwrap();
}

static UPLOAD_APP: FileSession = OnceLock::new();

/// The app with the one-display fixture, a custom image uploader on the provider mock.
fn upload_options() -> SessionOptions {
    let layout = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/display-layouts/single")
        .canonicalize()
        .expect("the fixture folder exists");
    let list = json!([{
        "Version": "17.0.0", "Name": "e2e", "DestinationType": "ImageUploader",
        "RequestMethod": "POST", "RequestURL": "https://uploads.example.test/upload",
        "Body": "MultipartFormData", "FileFormName": "file", "URL": "{json:link}"
    }]);
    let document = json!({ "CustomUploadersList": list, "CustomImageUploaderSelected": 0 });
    SessionOptions {
        env: vec![(
            "SHAREX_E2E_FAKE_CAPTURE".to_owned(),
            layout.to_string_lossy().into_owned(),
        )],
        seed: vec![("UploadersConfig.json".to_owned(), document.to_string())],
        mock_providers: true,
        ..options()
    }
}

/// Covers: [F-UI-12][S-SHELL-04][F-TASK-09] the icon shows with tooltip ShareX, the white variant follows the setting, progress shows while a task runs
#[test]
fn f_ui_12_fs_19_08_f_task_09_fs_07_06_s_shell_04_c01_s_shell_04_s02_the_icon_shows_with_tooltip_sharex_the_white_variant_follows_the_setting_progress_shows_while_a_task_runs()
 {
    run_test(
        &UPLOAD_APP,
        &upload_options(),
        "shell_tray_menu",
        "icon state",
        |s| {
            when_idle(&mut s.client)?;
            patch_application(
                &mut s.client,
                &json!({ "ShowTray": true, "UseWhiteShareXIcon": false }),
            )?;
            // 1. The icon and the tooltip
            let shown = wait_for(Duration::from_secs(10), "tray shown", || {
                let state = s.client.call("tray.state", json!({})).ok()?;
                (state["shown"] == true).then_some(state)
            })?;
            assert_eq!(
                (
                    shown["tooltip"].as_str(),
                    shown["white"].as_bool(),
                    shown["progress"].is_null()
                ),
                (Some("ShareX"), Some(false), true)
            );
            // 2. UseWhiteShareXIcon switches the drawn icon
            patch_application(&mut s.client, &json!({ "UseWhiteShareXIcon": true }))?;
            wait_for(Duration::from_secs(10), "white icon", || {
                (s.client.call("tray.state", json!({})).ok()?["white"] == true).then_some(())
            })?;
            // 3. A slow upload: the icon draws the progress while the task works, and the window title shows the percentage
            s.server.reply(
                "POST /__host/uploads.example.test/upload",
                MockReply {
                    body: br#"{"link":"https://cdn.example.test/a.png"}"#.to_vec(),
                    delay: Some(Duration::from_secs(4)),
                    ..MockReply::default()
                },
            );
            sx_e2e_client::pipeline::configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
            trigger_job(
                &mut s.client,
                "tasks.configure_upload",
                json!({ "imageDestination": "CustomImageUploader", "afterUpload": 0 }),
            )?;
            start_capture(&mut s.client, "SaveImageToFile, UploadImageToHost")?;
            let progress = wait_for(Duration::from_secs(10), "tray progress", || {
                s.client.call("tray.state", json!({})).ok()?["progress"].as_u64()
            })?;
            assert!(progress <= 100);
            let title = wait_for(Duration::from_secs(10), "title percentage", || {
                let state = s.client.call("window.state", json!({})).ok()?;
                let title = state["title"].as_str()?.to_owned();
                title.starts_with("ShareX - ").then_some(title)
            })?;
            assert!(title.ends_with('%'), "{title}");
            // 4. Done: the progress and the title percentage are gone
            when_idle(&mut s.client)?;
            wait_for(Duration::from_secs(10), "progress cleared", || {
                s.client.call("tray.state", json!({})).ok()?["progress"]
                    .is_null()
                    .then_some(())
            })?;
            wait_for(Duration::from_secs(10), "plain title", || {
                (s.client.call("window.state", json!({})).ok()?["title"] == "ShareX").then_some(())
            })?;
            Ok(())
        },
    )
    .unwrap();
}
