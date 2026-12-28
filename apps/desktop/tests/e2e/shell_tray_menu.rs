//! Port of `$TS` `apps/desktop/e2e/shell-tray-menu.test.ts` (S-SHELL-04, S-NEW-05, F-UI-01/02/03/06/12/13/14).
//!
//! The tray menu is read through the `tray.menu` control method (the rows the OS tray shows now; separators have no
//! row, a checked entry has the check mark in its label) and chosen through `tray.pick`; the icon is read through
//! `tray.state` and clicked through `tray.click`. Covered: the entries and their order, the upload-disabled gating,
//! the checkbox and radio edits of the default task settings, the icon state (tooltip, white variant, progress), the
//! click actions, Recent items and ShowTray. The macOS application menu and Dock menu and the windows the commands
//! open have no test yet; they are listed in `E2E-REPORT.md` with their `$TS` names and what they need.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{trigger_job, wait_for, when_idle};
use sx_e2e_client::main_window::{capture_tiles, node_in, patch_application, tasks_of};
use sx_e2e_client::mock_http::MockReply;
use sx_e2e_client::pipeline::{read_clipboard, shell_log, start_capture};
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};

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

/// Covers: [F-UI-14][F-UI-02][F-UI-03][F-UI-06][F-HK-11][S-SHELL-04][F-UI-01][FS-19-01] the tray menu lists every entry of the design in order ("..." labels and separators: see the report)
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
                "Recent items",
                "Actions toolbar",
                "Show ShareX",
                "Exit",
            ]
        );
        // The lists under Destinations carry names, never translation keys (owner review 2026-12-28 #8)
        assert_eq!(
            labels(&row(items, "Destinations")["children"]),
            [
                "Image uploader",
                "Text uploader",
                "File uploader",
                "URL shortener",
                "URL sharing service"
            ]
        );
        // 2. Capture ▸ ends with the cursor toggle (checked: the original shows the cursor by default) and the delay radio list
        let capture = &row(items, "Capture")["children"];
        let names = labels(capture);
        assert_eq!(
            &names[names.len() - 2..],
            ["\u{2713} Show cursor", "Screenshot delay: 0s"],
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
        // 5. Every row is enabled with uploads allowed, except Recent items while no task finished
        assert!(
            items
                .as_array()
                .unwrap()
                .iter()
                .all(|r| r["enabled"] == (r["label"] != "Recent items"))
        );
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

/// Whether the viewport `viewport` draws the node `id`.
fn draws(s: &mut sx_e2e_client::session::Session, viewport: &str, id: &str) -> Option<()> {
    let tree = s.client.inspect(viewport).ok()?;
    node_in(&tree, id).map(|_| ())
}

/// Covers: [S-TOOL-17][S-TOOL-18][F-UI-02] the Tools entries Animated GIF maker and Video player open their windows (R-13: both were dropped, a click did nothing)
#[test]
fn the_gif_maker_and_video_player_tool_entries_open_their_windows() {
    run_test(&APP, &options(), "shell_tray_menu", "video tools", |s| {
        when_idle(&mut s.client)?;
        // One row and one window per tool: the row id of the tray menu, the viewport the window draws in
        for (row, viewport) in [
            ("tool:AnimatedGifMaker", "gif-maker"),
            ("tool:VideoPlayer", "video-player"),
        ] {
            s.client.call("tray.pick", json!({ "id": row }))?;
            // The window draws a tree once it is open
            wait_for(Duration::from_secs(15), viewport, || {
                let tree = s.client.inspect(viewport).ok()?;
                tree["nodes"].as_array().filter(|n| !n.is_empty()).map(|_| ())
            })?;
        }
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SHELL-09][F-UI-02] the tray's Actions toolbar entry opens the strip, and a second pick closes it (R-13: the entry was dropped)
#[test]
fn the_actions_toolbar_tray_entry_opens_and_closes_the_strip() {
    run_test(&APP, &options(), "shell_tray_menu", "actions toolbar", |s| {
        when_idle(&mut s.client)?;
        // 1. The row opens the strip, which draws its handle
        s.client.call("tray.pick", json!({ "id": "actions-toolbar" }))?;
        wait_for(Duration::from_secs(15), "the strip", || {
            draws(s, "actions-toolbar", "s-at-handle")
        })?;
        // 2. The same row closes it again
        s.client.call("tray.pick", json!({ "id": "actions-toolbar" }))?;
        wait_for(Duration::from_secs(15), "the strip to close", || {
            draws(s, "actions-toolbar", "s-at-handle").is_none().then_some(())
        })?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-UI-13][S-SHELL-04] left click runs TrayLeftClickAction (OpenScreenshotsFolder opens the screenshots folder of the settings), middle click TrayMiddleClickAction (OpenHistory opens the history window)
#[test]
fn f_ui_13_s_shell_04_c02_left_click_runs_trayleftclickaction_middle_click_traymiddleclickaction() {
    run_test(&APP, &options(), "shell_tray_menu", "click actions", |s| {
        when_idle(&mut s.client)?;
        // 1. Left click without a double-click action runs at once: open the screenshots folder
        patch_application(
            &mut s.client,
            &json!({ "TrayLeftClickAction": "OpenScreenshotsFolder", "TrayLeftDoubleClickAction": "None", "TrayMiddleClickAction": "OpenHistory" }),
        )?;
        wait_for(Duration::from_secs(10), "tray shown", || {
            (s.client.call("tray.state", json!({})).ok()?["shown"] == true).then_some(())
        })?;
        s.client.call("app.reset", json!({}))?;
        let click = s.client.call("tray.click", json!({ "button": "click" }))?;
        assert_eq!(click["delivered"], true);
        // The folder is the default one below the personal folder: the dated sub-folder does not exist yet
        let default_folder = s.personal_folder.join("Screenshots").to_string_lossy().into_owned();
        let calls = wait_for(Duration::from_secs(10), "left click action", || {
            shell_log(&mut s.client).ok().filter(|c| !c.is_empty())
        })?;
        assert_eq!(
            calls
                .iter()
                .map(|c| (c.kind.as_str(), c.target.as_str()))
                .collect::<Vec<_>>(),
            [("path", default_folder.as_str())]
        );
        // 2. A custom screenshots folder from the settings is the one opened
        let custom = s.personal_folder.join("MyShots");
        std::fs::create_dir_all(&custom).map_err(|e| e.to_string())?;
        let custom_text = custom.to_string_lossy().into_owned();
        patch_application(
            &mut s.client,
            &json!({ "UseCustomScreenshotsPath": true, "CustomScreenshotsPath": custom_text }),
        )?;
        s.client.call("app.reset", json!({}))?;
        s.client.call("tray.click", json!({ "button": "click" }))?;
        let calls = wait_for(Duration::from_secs(10), "left click on the custom folder", || {
            shell_log(&mut s.client).ok().filter(|c| !c.is_empty())
        })?;
        assert_eq!(
            calls
                .iter()
                .map(|c| (c.kind.as_str(), c.target.as_str()))
                .collect::<Vec<_>>(),
            [("path", custom_text.as_str())]
        );
        // 3. Today's folder below it is the one opened once it exists (the sub-folder pattern names it)
        let today = custom.join("today");
        std::fs::create_dir_all(&today).map_err(|e| e.to_string())?;
        let today_text = today.to_string_lossy().into_owned();
        patch_application(&mut s.client, &json!({ "SaveImageSubFolderPattern": "today" }))?;
        s.client.call("app.reset", json!({}))?;
        s.client.call("tray.click", json!({ "button": "click" }))?;
        let calls = wait_for(Duration::from_secs(10), "left click on today's folder", || {
            shell_log(&mut s.client).ok().filter(|c| !c.is_empty())
        })?;
        assert_eq!(
            calls
                .iter()
                .map(|c| (c.kind.as_str(), c.target.as_str()))
                .collect::<Vec<_>>(),
            [("path", today_text.as_str())]
        );
        // 4. Middle click opens the history window
        s.client.call("tray.click", json!({ "button": "middle-click" }))?;
        wait_for(Duration::from_secs(10), "history window", || {
            draws(s, "history", "s-hist-01")
        })?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-UI-13][F-APP-20][FS-19-11][S-SHELL-01] closing the main window hides it to the tray; a double click on the icon runs TrayLeftDoubleClickAction (OpenMainWindow by default) and shows it again
#[test]
fn closing_hides_the_main_window_to_the_tray_and_a_double_click_on_the_icon_shows_it_again() {
    run_test(
        &APP,
        &options(),
        "shell_tray_menu",
        "close and double click",
        |s| {
            when_idle(&mut s.client)?;
            patch_application(
                &mut s.client,
                &json!({ "TrayLeftDoubleClickAction": "OpenMainWindow", "ShowTray": true }),
            )?;
            // 1. The title bar's close button hides the window instead of ending the app
            assert_eq!(s.client.call("window.state", json!({}))?["visible"], true);
            s.client.call("window.close", json!({}))?;
            wait_for(Duration::from_secs(10), "hidden to tray", || {
                (s.client.call("window.state", json!({})).ok()?["visible"] == false).then_some(())
            })?;
            // 2. The double click on the icon brings it back
            let click = s.client.call("tray.click", json!({ "button": "double-click" }))?;
            assert_eq!(click["delivered"], true);
            wait_for(Duration::from_secs(10), "shown again", || {
                (s.client.call("window.state", json!({})).ok()?["visible"] == true).then_some(())
            })?;
            Ok(())
        },
    )
    .unwrap();
}

/// Covers: [S-SHELL-04][FS-16-07][F-UI-14] Recent items is disabled while no task finished, then lists the last task by its file name with Copy and Open; Open launches the file and Copy puts its path on the clipboard; RecentTasksShowInTrayMenu off removes the entry
#[test]
fn s_shell_04_m18_recent_items_lists_the_last_task_with_copy_and_open() {
    run_test(
        &RECENT_APP,
        &upload_options(),
        "shell_tray_menu",
        "recent items",
        |s| {
            when_idle(&mut s.client)?;
            patch_application(&mut s.client, &json!({ "RecentTasksShowInTrayMenu": true }))?;
            // 1. No finished task: the entry is listed and disabled
            assert_eq!(row(&tray_rows(s)?, "Recent items")["enabled"], false);
            // 2. A capture finishes: the entry is enabled and holds the file's name with Copy and Open
            capture_tiles(&mut s.client, &s.personal_folder, 1)?;
            let file = tasks_of(&mut s.client)?[0]["filePath"]
                .as_str()
                .expect("the file path")
                .to_owned();
            let name = file.rsplit('/').next().expect("a file name").to_owned();
            let entry = wait_for(Duration::from_secs(10), "the recent entry", || {
                let rows = tray_rows(s).ok()?;
                let recent = row(&rows, "Recent items");
                (recent["enabled"] == true).then(|| recent["children"].clone())
            })?;
            assert_eq!(labels(&entry), std::slice::from_ref(&name));
            let task = row(&entry, &name);
            assert_eq!(labels(&task["children"]), ["Copy", "Open"]);
            let (copy, open) = (
                task["children"][0]["id"].clone(),
                task["children"][1]["id"].clone(),
            );
            // 3. Open launches the file through the shell
            s.client.call("tray.pick", json!({ "id": open }))?;
            let calls = wait_for(Duration::from_secs(10), "the launcher call", || {
                shell_log(&mut s.client).ok().filter(|c| !c.is_empty())
            })?;
            assert_eq!(
                calls
                    .iter()
                    .map(|c| (c.kind.as_str(), c.target.as_str()))
                    .collect::<Vec<_>>(),
                [("path", file.as_str())]
            );
            // 4. Copy puts the file's path on the clipboard
            s.client.call("tray.pick", json!({ "id": copy }))?;
            wait_for(Duration::from_secs(10), "the copied path", || {
                read_clipboard(&mut s.client)
                    .ok()
                    .and_then(|c| c.text)
                    .filter(|t| *t == file)
            })?;
            // 5. Switching the setting off removes the entry
            patch_application(&mut s.client, &json!({ "RecentTasksShowInTrayMenu": false }))?;
            wait_for(Duration::from_secs(10), "no recent entry", || {
                let rows = tray_rows(s).ok()?;
                (!labels(&rows).contains(&"Recent items".to_owned())).then_some(())
            })?;
            Ok(())
        },
    )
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
/// A launch of its own for the Recent items case: the list must start empty, and the other captures of this file fill it.
static RECENT_APP: FileSession = OnceLock::new();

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

// ---------------------------------------------------------------------------------------------------------------------
// R-19: what the macOS menu bar and the Dock menu run when a row is chosen.
//
// The native menu bar and the Dock menu cannot be driven or read through the control channel. The app keeps one table from a
// row id to its action for both menus and receives a click as `TrayEvent::MenuItem(id)`, the event a tray row sends; `tray.pick`
// with a menu-bar or Dock row id (`file:upload`, `help:docs`, `app:quit`, `dock:OpenHistory`) feeds that same event. These tests
// therefore prove what a click does. They do NOT prove that the rows are installed in the menu bar or the Dock: that stays NOT
// VERIFIED until the owner looks (`cargo run -p sharex-desktop`, the menu bar, a right click on the Dock icon).
// ---------------------------------------------------------------------------------------------------------------------

/// A launch of its own for the File menu case: a custom file uploader on the provider mock.
static MENU_UPLOAD_APP: FileSession = OnceLock::new();

/// The app with a custom file uploader on the provider mock, and the file destination set to it.
fn menu_upload_options() -> SessionOptions {
    let list = json!([{
        "Version": "17.0.0", "Name": "Files", "DestinationType": "FileUploader",
        "RequestMethod": "POST", "RequestURL": "https://uploads.example.test/file",
        "Body": "MultipartFormData", "FileFormName": "file", "URL": "{json:link}"
    }]);
    SessionOptions {
        seed: vec![
            (
                "UploadersConfig.json".to_owned(),
                json!({ "CustomUploadersList": list, "CustomFileUploaderSelected": 0 }).to_string(),
            ),
            (
                "ApplicationConfig.json".to_owned(),
                json!({ "DefaultTaskSettings": { "FileDestination": "CustomFileUploader" } }).to_string(),
            ),
        ],
        mock_providers: true,
        ..options()
    }
}

/// Covers: [S-NEW-05][FS-19-12][F-UP-01] File > Upload file… runs the FileUpload job: the file chosen in the dialog reaches the host
/// A click on the row `file:upload` (`$TS` `buildApplicationMenuTemplate`: `{ type: "job", job: "FileUpload" }`).
#[test]
fn the_file_menu_upload_file_row_runs_the_file_upload_job_and_the_chosen_file_reaches_the_host() {
    run_test(
        &MENU_UPLOAD_APP,
        &menu_upload_options(),
        "shell_tray_menu",
        "file menu",
        |s| {
            when_idle(&mut s.client)?;
            s.server.reply(
                "POST /__host/uploads.example.test/file",
                MockReply {
                    body: br#"{"link":"https://cdn.example.test/menu"}"#.to_vec(),
                    ..MockReply::default()
                },
            );
            // 1. The next open dialog answers with this file
            let file = s.personal_folder.join("from-menu.bin");
            std::fs::write(&file, "FILE-MENU-PAYLOAD").map_err(|e| e.to_string())?;
            sx_e2e_client::editor::answer_dialog(&mut s.client, "open", Some(&file))?;
            // 2. The File menu's row is chosen
            s.client.call("tray.pick", json!({ "id": "file:upload" }))?;
            // 3. The dialog was asked for ("ShareX - File upload"), and the chosen file reached the host
            wait_for(Duration::from_secs(30), "the file upload request", || {
                s.server
                    .received()
                    .iter()
                    .any(|r| {
                        r.method == "POST" && String::from_utf8_lossy(&r.body).contains("FILE-MENU-PAYLOAD")
                    })
                    .then_some(())
            })?;
            let shown = s.client.call("platform.fake.dialogs.shown", json!({}))?;
            assert_eq!(shown[0]["title"], "ShareX - File upload", "{shown}");
            Ok(())
        },
    )
    .unwrap();
}

/// Covers: [S-NEW-05][FS-19-12] the ShareX menu's About row opens the About window; the two Help rows open the documentation and the issue tracker
/// Ported: `$TS` app-menu-mac.test.ts "runs the core actions and the commands behind each entry" (About, docs, issue)
#[test]
fn s_new_05_m01_s_new_05_m07_about_sharex_opens_the_about_window_help_items_open_the_web_pages() {
    // An app of its own: a window or a launcher call left by another test of this file must not satisfy the checks
    let mut app = Session::start(&options()).unwrap();
    let outcome = (|| -> Result<(), String> {
        let s = &mut app;
        when_idle(&mut s.client)?;
        // 1. About ShareX opens the About window
        s.client.call("tray.pick", json!({ "id": "app:about" }))?;
        wait_for(Duration::from_secs(10), "the About window", || {
            draws(s, "about", "s-about-version")
        })?;
        // 2. Help > Documentation and Report an issue go to the launcher, in this order and nothing else
        s.client.call("tray.pick", json!({ "id": "help:docs" }))?;
        s.client.call("tray.pick", json!({ "id": "help:issues" }))?;
        when_idle(&mut s.client)?;
        let calls: Vec<(String, String)> = shell_log(&mut s.client)?
            .into_iter()
            .map(|c| (c.kind, c.target))
            .collect();
        assert_eq!(
            calls,
            [
                ("url".to_owned(), "https://getsharex.com/docs".to_owned()),
                (
                    "url".to_owned(),
                    "https://github.com/ShareX/ShareX/issues".to_owned()
                ),
            ]
        );
        Ok(())
    })();
    app.close();
    outcome.unwrap();
}

/// Covers: [S-NEW-05][FS-19-12] the Dock menu's Open history row opens the history window
/// Ported: `$TS` app-menu-mac.test.ts "lists the five commands then the recent items, and runs their jobs" (OpenHistory)
#[test]
fn s_new_05_m08_the_dock_menu_offers_the_quick_commands_open_history_opens_the_history_window() {
    // An app of its own: the history window must not be open before the row is chosen
    let mut app = Session::start(&options()).unwrap();
    let outcome = (|| -> Result<(), String> {
        let s = &mut app;
        when_idle(&mut s.client)?;
        // 1. No history window before the row is chosen
        assert!(draws(s, "history", "s-hist-01").is_none());
        // 2. The Dock row runs the OpenHistory job
        s.client.call("tray.pick", json!({ "id": "dock:OpenHistory" }))?;
        wait_for(Duration::from_secs(10), "the history window", || {
            draws(s, "history", "s-hist-01")
        })?;
        Ok(())
    })();
    app.close();
    outcome.unwrap();
}

/// Covers: [S-NEW-05][FS-19-12][F-APP-15] Quit ShareX ends the app with code 0 while no window is open (the main window is hidden to the tray)
/// Ported: `$TS` app-menu-mac.ts (Quit goes through the exit action: ⌘Q must work with no window to receive the key)
#[test]
fn quit_in_the_sharex_menu_ends_the_app_with_code_zero_while_no_window_is_open() {
    // 1. An app of its own: it is going to end
    let mut app = sx_e2e_client::session::Session::start(&options()).unwrap();
    when_idle(&mut app.client).unwrap();
    // 2. No window is open: the main window is hidden to the tray (no hint toast either)
    patch_application(
        &mut app.client,
        &json!({ "ShowTray": true, "FirstTimeMinimizeToTray": false }),
    )
    .unwrap();
    app.client.call("window.close", json!({})).unwrap();
    wait_for(Duration::from_secs(10), "the main window to hide", || {
        (app.client.call("window.state", json!({})).ok()?["visible"] == false).then_some(())
    })
    .unwrap();
    // 3. The row's click ends the process by itself, with code 0
    app.client.call("tray.pick", json!({ "id": "app:quit" })).unwrap();
    assert_eq!(app.wait_exit(Duration::from_secs(20)), Some(0), "exit code");
}

/// The recent list the start-up cases store in `ApplicationConfig.json`: oldest first, as the document keeps it. A file
/// only, a task with a file and a link, and a newest file only.
fn stored_recent() -> Value {
    json!([
        { "FilePath": "/stored/older.png", "Time": "2026-12-01T10:00:00" },
        { "FilePath": "/stored/shot.png", "URL": "https://example.test/stored-link", "Time": "2026-12-02T10:00:00" },
        { "FilePath": "/stored/newest.png", "Time": "2026-12-03T10:00:00" }
    ])
}

/// Starts the app with a document that already stores `stored_recent()`, runs `body` and always closes the app. `save` is
/// `RecentTasksSave`, `most_recent_first` is `RecentTasksTrayMenuMostRecentFirst`. Every case needs its own launch: the
/// list is loaded once, at start-up.
fn launch_with_stored_recent(
    save: bool,
    most_recent_first: bool,
    body: impl FnOnce(&mut Session) -> Result<(), String>,
) -> Result<(), String> {
    // 1. The document of an earlier run of the app
    let document = json!({
        "RecentTasks": stored_recent(),
        "RecentTasksSave": save,
        "RecentTasksShowInTrayMenu": true,
        "RecentTasksTrayMenuMostRecentFirst": most_recent_first,
        "RecentTasksMaxCount": 10,
        "ShowTray": true,
    });
    let options = SessionOptions {
        seed: vec![("ApplicationConfig.json".to_owned(), document.to_string())],
        ..options()
    };
    // 2. A fresh start reads it; the body runs, then the app is closed whatever the body did
    let mut s = Session::start(&options)?;
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| body(&mut s)));
    s.close();
    // 3. A panic of the body goes on once the app is closed
    match outcome {
        Ok(result) => result,
        Err(panic) => std::panic::resume_unwind(panic),
    }
}

/// The labels of the children of a tray row; none when the row has no children at all.
fn children_labels(row: &Value) -> Vec<String> {
    // A row without a list of children has nothing under it
    if row["children"].is_array() {
        labels(&row["children"])
    } else {
        Vec::new()
    }
}

/// The labels under the tray's Recent items right now.
fn recent_labels(s: &mut Session) -> Result<Vec<String>, String> {
    let rows = tray_rows(s)?;
    Ok(children_labels(row(&rows, "Recent items")))
}

/// Covers: [FS-16-07][F-APP-14] a start with RecentTasksSave on shows the stored tasks in Recent items, by file name or link, in the RecentTasksTrayMenuMostRecentFirst order, and a later settings edit neither loads nor duplicates them
///
/// Spec: flow 16 section 4 and `$TS` `recent-tasks-service.ts` (`load` at start-up when `recentTasksSave`; `trayItems` is
/// reversed with `recentTasksTrayMenuMostRecentFirst`; a task with a link shows the link, a file only shows its name).
#[test]
fn fs_16_07_a_start_with_recent_tasks_save_on_shows_the_stored_tasks_in_recent_items() {
    let outcome = launch_with_stored_recent(true, true, |s| {
        when_idle(&mut s.client)?;
        // 1. The three stored tasks are listed, newest first, with no task done in this run
        let loaded = wait_for(
            Duration::from_secs(10),
            "the stored tasks in Recent items",
            || {
                let rows = tray_rows(s).ok()?;
                let recent = row(&rows, "Recent items");
                (recent["enabled"] == true).then(|| labels(&recent["children"]))
            },
        )?;
        assert_eq!(
            loaded,
            ["newest.png", "https://example.test/stored-link", "older.png"]
        );
        // 2. The first entry is the newest stored file: Open launches that file
        let rows = tray_rows(s)?;
        let newest = row(&row(&rows, "Recent items")["children"], "newest.png").clone();
        s.client
            .call("tray.pick", json!({ "id": newest["children"][1]["id"].clone() }))?;
        let calls = wait_for(Duration::from_secs(10), "the launcher call", || {
            shell_log(&mut s.client).ok().filter(|c| !c.is_empty())
        })?;
        assert_eq!(
            calls
                .iter()
                .map(|c| (c.kind.as_str(), c.target.as_str()))
                .collect::<Vec<_>>(),
            [("path", "/stored/newest.png")]
        );
        // 3. Edits of the settings that touch the list: the order flips and the cap grows; the same three tasks stay
        patch_application(
            &mut s.client,
            &json!({ "RecentTasksTrayMenuMostRecentFirst": false, "RecentTasksMaxCount": 20 }),
        )?;
        let flipped = wait_for(Duration::from_secs(10), "the order of the list flipped", || {
            let now = recent_labels(s).ok()?;
            (now.first().map(String::as_str) == Some("older.png")).then_some(now)
        })?;
        assert_eq!(
            flipped,
            ["older.png", "https://example.test/stored-link", "newest.png"]
        );
        // 4. The list is still the three stored tasks a moment later: nothing loaded it a second time
        when_idle(&mut s.client)?;
        assert_eq!(recent_labels(s)?, flipped);
        Ok(())
    });
    outcome.unwrap();
}

/// Covers: [UI-F-5-03][F-UI-13] a tray click whose action is IndexFolder runs the job: it asks for a folder and opens no indexer window (only the menu entry opens the window)
#[test]
fn ui_f_5_03_a_tray_click_with_the_indexfolder_action_asks_for_a_folder_and_opens_no_window() {
    run_test(&APP, &options(), "shell_tray_menu", "click index folder", |s| {
        when_idle(&mut s.client)?;
        patch_application(
            &mut s.client,
            &json!({ "TrayLeftClickAction": "IndexFolder", "TrayLeftDoubleClickAction": "None" }),
        )?;
        wait_for(Duration::from_secs(10), "tray shown", || {
            (s.client.call("tray.state", json!({})).ok()?["shown"] == true).then_some(())
        })?;
        s.client.call("app.reset", json!({}))?;
        // 1. The folder picker answers with a cancel; the click is delivered
        let click = s.client.call("tray.click", json!({ "button": "click" }))?;
        assert_eq!(click["delivered"], true);
        // 2. The job asked for a folder
        wait_for(Duration::from_secs(10), "the folder picker", || {
            let shown = s.client.call("platform.fake.dialogs.shown", json!({})).ok()?;
            shown.as_array().filter(|d| d.len() == 1).map(|_| ())
        })?;
        // 3. And the Directory indexer window did not open
        let ids =
            sx_e2e_client::screens::test_ids_in(&s.client.inspect("directory-indexer").unwrap_or_default());
        assert!(!ids.contains(&"s-ix-generate".to_owned()), "{ids:?}");
        Ok(())
    })
    .unwrap();
}

/// Covers: [FS-16-07][F-APP-14] a start with RecentTasksSave off does not load the stored tasks: Recent items stays disabled and empty
///
/// Spec: `$TS` `recent-tasks-service.ts` `load`: the stored list is restored only when `recentTasksSave` is on.
#[test]
fn fs_16_07_a_start_with_recent_tasks_save_off_does_not_load_the_stored_tasks() {
    let outcome = launch_with_stored_recent(false, true, |s| {
        when_idle(&mut s.client)?;
        // 1. The entry is listed (RecentTasksShowInTrayMenu is on) but disabled and holds no task
        let rows = tray_rows(s)?;
        let recent = row(&rows, "Recent items").clone();
        assert_eq!(recent["enabled"], false, "{recent}");
        assert_eq!(children_labels(&recent), Vec::<String>::new());
        // 2. An edit of the settings does not bring the stored tasks back either
        patch_application(&mut s.client, &json!({ "RecentTasksMaxCount": 20 }))?;
        when_idle(&mut s.client)?;
        assert_eq!(recent_labels(s)?, Vec::<String>::new());
        Ok(())
    });
    outcome.unwrap();
}
