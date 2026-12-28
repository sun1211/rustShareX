//! Port of `$TS` `apps/desktop/e2e/shell-main-window.test.ts` (S-SHELL-01..03, F-UI-08..11, FS-19-*).
//!
//! The chrome (size, title), the theme toggle and the pin, the navigation list and its submenus, the upload-disabled
//! gating, the after-capture checkbox, the tiles (title, picture, selection) and the tile context menu run against the
//! real window; captures come from the fake display fixture. The Tools edit mode, the empty-state hotkey rows and the
//! close-to-tray hint run too. What still has no test (the drop overlay and OS drag, the tile combine, the shortcuts
//! that open the editor and pin windows) is listed in `E2E-REPORT.md` with its `$TS` name and what it waits for.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{trigger_job, wait_for, when_idle};
use sx_e2e_client::main_window::{
    capture_tiles, click_node, menu_rows, node_in, patch_application, selected_ids, tasks_of, tile_ids,
    wait_no_node, wait_node,
};
use sx_e2e_client::pipeline::{configure_pipeline, read_clipboard, saved_names, start_capture};
use sx_e2e_client::png::{decode_png, pixel_at};
use sx_e2e_client::screens::{test_ids_in, texts_in, top_of};
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

/// The app launch of this file.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

static CAPTURE_APP: FileSession = OnceLock::new();
static HIDDEN_TOAST_APP: FileSession = OnceLock::new();

/// The app with the one-display fixture as its screen (the tile cases).
fn capture_options() -> SessionOptions {
    let layout = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/display-layouts/single")
        .canonicalize()
        .expect("the fixture folder exists");
    SessionOptions {
        env: vec![
            (
                "SHAREX_E2E_FAKE_CAPTURE".to_owned(),
                layout.to_string_lossy().into_owned(),
            ),
            // No desktop windows: a real window under the region (an IDE) would name the capture after its app
            // (`NameFormatPatternActiveWindow`) instead of the `shot` pattern these tests expect
            (
                "SHAREX_E2E_FAKE_WINDOWS".to_owned(),
                r#"{"windows":[],"active":""}"#.to_owned(),
            ),
        ],
        ..options()
    }
}

/// The default display settings every test starts from (`beforeEach` of the `$TS` suite).
fn default_display(s: &mut sx_e2e_client::session::Session) -> Result<(), String> {
    patch_application(
        &mut s.client,
        &json!({
            "DisableUpload": false,
            "ShowThumbnailTitle": true,
            "ThemeOptions": { "UseSystemTheme": false, "Theme": "Dark" },
            "ShowTray": true,
        }),
    )
}

/// The brightness (0..255) of the main window's content background, read from a screenshot.
fn background_brightness(s: &mut sx_e2e_client::session::Session) -> Result<u32, String> {
    let png = decode_png(&s.client.screenshot("main")?)?;
    // A point inside the content panel, away from the tiles, the title bar and the navigation
    let [r, g, b, _] = pixel_at(&png, png.width() - 12, png.height() - 12)?;
    Ok((u32::from(r) + u32::from(g) + u32::from(b)) / 3)
}

/// Whether the navigation button `id` is disabled.
fn nav_disabled(s: &mut sx_e2e_client::session::Session, id: &str) -> Result<bool, String> {
    let tree = s.client.inspect("main")?;
    let node = node_in(&tree, &format!("s-main-nav-{id}")).ok_or_else(|| format!("no nav {id}"))?;
    Ok(node["enabled"] == false)
}

/// Covers: [S-SHELL-01][F-UI-08][F-UI-10][FS-19-01] opens 900 × 720 at least 760 wide, resizable, titled ShareX (minimum width and resizable flag: native window state, R5-09 follow-up)
#[test]
fn s_shell_01_o1_s_shell_01_w1_opens_900_720_at_least_760_wide_resizable_titled_sharex() {
    run_test(&APP, &options(), "shell_main_window", "chrome", |s| {
        when_idle(&mut s.client)?;
        let tree = s.client.inspect("main")?;
        // 1. The title bar carries the app name and the window content is drawn
        assert!(texts_in(&tree).iter().any(|t| t == "ShareX"));
        let ids = test_ids_in(&tree);
        assert!(ids.contains(&"s-main-root".to_owned()));
        // 2. The content spans 900 × 720 less the window margins: the furthest right and bottom edges of the nodes
        let edge = |index: usize| {
            tree["nodes"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|n| n["bounds"][index].as_f64())
                .fold(0.0_f64, f64::max)
        };
        assert!((880.0..=900.0).contains(&edge(2)), "right edge {}", edge(2));
        assert!((690.0..=720.0).contains(&edge(3)), "bottom edge {}", edge(3));
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SHELL-02][F-UI-09] the navigation lists every entry; submenus open with their items
#[test]
fn s_shell_02_o1_s_shell_02_c01_c18_the_navigation_lists_every_entry_submenus_open_with_their_items() {
    run_test(&APP, &options(), "shell_main_window", "navigation", |s| {
        when_idle(&mut s.client)?;
        let tree = s.client.inspect("main")?;
        let ids = test_ids_in(&tree);
        // 1. The first seven entries in the order of the design
        let order = [
            "capture",
            "upload",
            "workflows",
            "tools",
            "after-capture",
            "after-upload",
            "destinations",
        ];
        let tops: Vec<f64> = order
            .iter()
            .map(|e| top_of(&tree, &format!("s-main-nav-{e}")).unwrap_or(f64::NAN))
            .collect();
        assert!(tops.windows(2).all(|p| p[0] < p[1]), "{tops:?}");
        // 2. The settings windows, the folder and history jobs, Debug and About follow
        for id in [
            "window-application-settings",
            "window-task-settings",
            "window-hotkey-settings",
            "window-destination-settings",
            "window-custom-uploader-settings",
            "job-openscreenshotsfolder",
            "job-openhistory",
            "job-openimagehistory",
            "debug",
            "about",
        ] {
            assert!(ids.contains(&format!("s-main-nav-{id}")), "{id} in {ids:?}");
        }
        // 3. Capture opens with Fullscreen (PrintScreen) in it; Escape closes it
        click_node(&mut s.client, "s-main-nav-capture", "left", &[])?;
        wait_node(&mut s.client, "s-main-menu-job-printscreen")?;
        s.client.call("ui.key", json!({"key": "Escape"}))?;
        wait_no_node(&mut s.client, "s-main-menu-job-printscreen")?;
        // 4. Debug lists the log and the five test uploads: at least six entries
        let before: BTreeSet<String> = test_ids_in(&s.client.inspect("main")?).into_iter().collect();
        click_node(&mut s.client, "s-main-nav-debug", "left", &[])?;
        let opened = wait_for(Duration::from_secs(15), "debug entries", || {
            let after: BTreeSet<String> = test_ids_in(&s.client.inspect("main").ok()?).into_iter().collect();
            let new: Vec<String> = after
                .difference(&before)
                .filter(|id| id.starts_with("s-main-menu-"))
                .cloned()
                .collect();
            (new.len() >= 6).then_some(new)
        })?;
        assert!(opened.len() >= 6, "{} debug entries: {opened:?}", opened.len());
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SHELL-01] the theme toggle switches the theme; the pin toggles always-on-top on the native window
#[test]
fn s_shell_01_c01_the_theme_toggle_switches_the_theme_the_pin_toggles_always_on_top_on_the_native_window() {
    run_test(&APP, &options(), "shell_main_window", "theme and pin", |s| {
        when_idle(&mut s.client)?;
        default_display(s)?;
        // 1. Dark theme: the toggle names the shown theme; a click saves Light without following the system
        let tree = s.client.inspect("main")?;
        assert_eq!(node_in(&tree, "s-main-theme-toggle").unwrap()["label"], "Dark");
        let dark = background_brightness(s)?;
        assert!(dark < 100, "dark background {dark}");
        click_node(&mut s.client, "s-main-theme-toggle", "left", &[])?;
        // 2. The appearance really changes: the label, the saved theme and the pixels follow
        wait_for(Duration::from_secs(10), "light theme", || {
            let tree = s.client.inspect("main").ok()?;
            (node_in(&tree, "s-main-theme-toggle")?["label"] == "Light").then_some(())
        })?;
        let light = wait_for(Duration::from_secs(10), "light pixels", || {
            background_brightness(s).ok().filter(|b| *b > 150)
        })?;
        assert!(light > dark, "light {light} dark {dark}");
        // 3. The pin: pressed state and the native window's level follow each click
        let native = s.client.call("window.state", json!({}))?;
        assert_eq!(native["topmost"], false);
        click_node(&mut s.client, "s-main-topmost-toggle", "left", &[])?;
        let on = wait_for(Duration::from_secs(10), "topmost on", || {
            let state = s.client.call("window.state", json!({})).ok()?;
            (state["topmost"] == true).then_some(state)
        })?;
        assert_eq!(on["title"], "ShareX");
        let tree = s.client.inspect("main")?;
        assert_eq!(node_in(&tree, "s-main-topmost-toggle").unwrap()["selected"], true);
        click_node(&mut s.client, "s-main-topmost-toggle", "left", &[])?;
        wait_for(Duration::from_secs(10), "topmost off", || {
            let state = s.client.call("window.state", json!({})).ok()?;
            (state["topmost"] == false).then_some(())
        })?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [FS-19-09][FS-19-02][S-SHELL-02] upload disabled gates (the Upload entry is disabled, not removed) Upload, After upload tasks, Destinations, Destination settings and Custom uploader settings; the rest stays enabled
#[test]
fn fs_19_09_upload_disabled_gates_upload_after_upload_tasks_destinations_destination_settings_and_custom_uploader_settings_the_rest_stays_enabled()
 {
    run_test(&APP, &options(), "shell_main_window", "upload gating", |s| {
        when_idle(&mut s.client)?;
        default_display(s)?;
        let gated = [
            "upload",
            "after-upload",
            "destinations",
            "window-destination-settings",
            "window-custom-uploader-settings",
        ];
        let open = [
            "capture",
            "after-capture",
            "window-application-settings",
            "job-openhistory",
        ];
        // 1. The setting off: every entry works
        for id in gated {
            assert!(!nav_disabled(s, id)?, "{id} disabled with uploads allowed");
        }
        // The upload entries are listed, so "disabled" is not "removed"
        let tree = s.client.inspect("main")?;
        assert!(node_in(&tree, "s-main-nav-upload").is_some());
        // 2. The setting on: only the upload-related entries are disabled
        patch_application(&mut s.client, &json!({ "DisableUpload": true }))?;
        // The menu re-reads the setting on the next frame
        wait_for(Duration::from_secs(10), "upload entries disabled", || {
            gated
                .iter()
                .all(|id| nav_disabled(s, id).unwrap_or(false))
                .then_some(())
        })?;
        // Entries that do not upload keep working
        for id in open {
            assert!(!nav_disabled(s, id)?, "{id} disabled with uploads off");
        }
        // 3. Back off: they are enabled again
        patch_application(&mut s.client, &json!({ "DisableUpload": false }))?;
        wait_for(Duration::from_secs(10), "upload entries enabled", || {
            gated
                .iter()
                .all(|id| nav_disabled(s, id).map(|d| !d).unwrap_or(false))
                .then_some(())
        })?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SHELL-02] an after-capture checkbox is saved to the default task settings
#[test]
fn s_shell_02_c07_an_after_capture_checkbox_is_saved_to_the_default_task_settings() {
    run_test(
        &APP,
        &options(),
        "shell_main_window",
        "after capture checkbox",
        |s| {
            when_idle(&mut s.client)?;
            default_display(s)?;
            click_node(&mut s.client, "s-main-nav-after-capture", "left", &[])?;
            let pin = "s-main-menu-after-capture-pintoscreen";
            let tree = wait_node(&mut s.client, pin)?;
            let node = node_in(&tree, pin).unwrap();
            assert_eq!(
                (node["role"].as_str(), node["selected"].as_bool()),
                (Some("MenuItemCheckBox"), Some(false))
            );
            click_node(&mut s.client, pin, "left", &[])?;
            // The menu re-reads the settings when it opens: reopen until the flag shows checked
            wait_for(Duration::from_secs(10), "flag saved", || {
                let tree = s.client.inspect("main").ok()?;
                // Closed: open it; open and checked: done; open but stale: close it so the next round reads again
                match node_in(&tree, pin) {
                    None => {
                        click_node(&mut s.client, "s-main-nav-after-capture", "left", &[]).ok()?;
                        None
                    }
                    Some(n) if n["selected"] == true => Some(()),
                    Some(_) => {
                        s.client.call("ui.key", json!({ "key": "Escape" })).ok()?;
                        None
                    }
                }
            })?;
            // The flag is in the saved document too
            let personal = s.personal_folder.clone();
            wait_for(Duration::from_secs(10), "flag written to disk", || {
                let config = sx_e2e_client::harness::read_application_config(&personal).ok()??;
                let flags = config["DefaultTaskSettings"]["AfterCaptureJob"]
                    .as_str()?
                    .to_owned();
                flags.contains("PinToScreen").then_some(())
            })?;
            // 2. The same checkbox again turns the flag off (a toggle, not a set)
            click_node(&mut s.client, pin, "left", &[])?;
            wait_for(Duration::from_secs(10), "flag cleared on disk", || {
                let config = sx_e2e_client::harness::read_application_config(&personal).ok()??;
                let flags = config["DefaultTaskSettings"]["AfterCaptureJob"]
                    .as_str()?
                    .to_owned();
                (!flags.contains("PinToScreen")).then_some(())
            })?;
            Ok(())
        },
    )
    .unwrap();
}

/// Covers: [S-SHELL-01][F-TASK-28][FS-19-03][FS-19-07] tiles have title, picture and selection; Ctrl and Shift click select
#[test]
fn s_shell_01_c05_c11_s_shell_01_k01_tiles_have_title_picture_and_selection_ctrl_and_shift_click_select() {
    run_test(
        &CAPTURE_APP,
        &capture_options(),
        "shell_main_window",
        "tiles",
        |s| {
            default_display(s)?;
            let ids = capture_tiles(&mut s.client, &s.personal_folder, 2)?;
            let (a, b) = (ids[0].clone(), ids[1].clone());
            let tile = |id: &str| format!("s-main-tile-{id}");
            // 1. Title, picture and no badges for finished pictures; the kind is image
            let tree = s.client.inspect("main")?;
            assert!(node_in(&tree, &format!("s-main-tile-title-{a}")).is_some());
            assert!(node_in(&tree, &format!("s-main-tile-failed-{a}")).is_none());
            assert_eq!(node_in(&tree, &tile(&a)).unwrap()["value"], "image");
            // 2. A plain click selects one; the modifier adds; Shift selects the range
            click_node(&mut s.client, &tile(&a), "left", &[])?;
            assert_eq!(selected_ids(&s.client.inspect("main")?), std::slice::from_ref(&a));
            click_node(&mut s.client, &tile(&b), "left", &["command"])?;
            let both: BTreeSet<String> = selected_ids(&s.client.inspect("main")?).into_iter().collect();
            assert_eq!(both, BTreeSet::from([a.clone(), b.clone()]));
            click_node(&mut s.client, &tile(&b), "left", &[])?;
            click_node(&mut s.client, &tile(&a), "left", &["shift"])?;
            let range: BTreeSet<String> = selected_ids(&s.client.inspect("main")?).into_iter().collect();
            assert_eq!(range, BTreeSet::from([a.clone(), b.clone()]));
            // 3. ShowThumbnailTitle off hides the title
            patch_application(&mut s.client, &json!({ "ShowThumbnailTitle": false }))?;
            wait_no_node(&mut s.client, &format!("s-main-tile-title-{a}"))?;
            assert_eq!(tile_ids(&s.client.inspect("main")?).len(), 2);
            Ok(())
        },
    )
    .unwrap();
}

/// Covers: [S-SHELL-01][F-TASK-28][FS-19-03][FS-19-07] the context menu of an image file lists the applicable entries in order; the background menu clears
#[test]
fn s_shell_01_m01_m28_the_context_menu_of_an_image_file_lists_the_applicable_entries_in_order_the_background_menu_clears()
 {
    run_test(
        &CAPTURE_APP,
        &capture_options(),
        "shell_main_window",
        "tile menu",
        |s| {
            default_display(s)?;
            let ids = capture_tiles(&mut s.client, &s.personal_folder, 1)?;
            let a = ids[0].clone();
            click_node(&mut s.client, &format!("s-main-tile-{a}"), "right", &[])?;
            let tree = wait_node(&mut s.client, "s-main-task-menu")?;
            // 1. The top level, in the order of `$TS` (dividers have no row; the Open and Copy rows are nested)
            let top = menu_rows(&tree);
            assert_eq!(
                top,
                [
                    "open",
                    "copy",
                    "upload",
                    "edit-image",
                    "resize-image",
                    "beautify-image",
                    "add-effects",
                    "pin",
                    "delete-item",
                    "delete-file",
                    "analyze-image",
                    "lens-search",
                    "bing-search",
                    "show-qr",
                    "ocr",
                    "clear"
                ]
            );
            // 2. Copy > File path puts the path on the clipboard
            let task = tasks_of(&mut s.client)?.remove(0);
            let path = task["filePath"].as_str().unwrap().to_owned();
            click_node(&mut s.client, "s-main-menu-copy", "left", &[])?;
            wait_node(&mut s.client, "s-main-menu-copy-file-path")?;
            click_node(&mut s.client, "s-main-menu-copy-file-path", "left", &[])?;
            wait_for(Duration::from_secs(10), "path copied", || {
                read_clipboard(&mut s.client)
                    .ok()
                    .and_then(|c| c.text)
                    .filter(|t| *t == path)
            })?;
            // 3. Background menu: only "Clear thumbnail view", which empties the grid but keeps the file
            s.client
                .call("ui.click", json!({ "x": 880, "y": 700, "button": "right" }))?;
            wait_node(&mut s.client, "s-main-menu-clear")?;
            click_node(&mut s.client, "s-main-menu-clear", "left", &[])?;
            wait_for(Duration::from_secs(10), "cleared", || {
                tasks_of(&mut s.client).ok().filter(Vec::is_empty).map(|_| ())
            })?;
            assert!(std::path::Path::new(&path).exists());
            Ok(())
        },
    )
    .unwrap();
}

/// The `FirstTimeMinimizeToTray` member of the application document as the app shares it, `None` before it is read.
fn first_time_flag(s: &mut sx_e2e_client::session::Session) -> Result<Option<bool>, String> {
    let state = s.client.call("state.inspect", json!({}))?;
    Ok(
        state["slices"]["sx_contracts::shared::app_config_view::AppConfigView"]["menu_settings"]
            ["FirstTimeMinimizeToTray"]
            .as_bool(),
    )
}

/// Whether the toast window shows the tray hint now.
fn tray_hint_shown(s: &mut sx_e2e_client::session::Session) -> bool {
    s.client.inspect("toast").is_ok_and(|tree| {
        texts_in(&tree)
            .iter()
            .any(|t| t == "ShareX is minimized to the system tray.")
    })
}

/// Covers: [F-APP-20][FS-19-11][S-SHELL-01] closing hides to the tray, the first time with the toast "ShareX is minimized to the system tray." and FirstTimeMinimizeToTray cleared; the second close shows no toast
#[test]
fn f_app_20_fs_19_11_s_shell_01_w1_closing_hides_to_the_tray_the_first_time_with_the_toast() {
    run_test(&APP, &options(), "shell_main_window", "close to tray", |s| {
        when_idle(&mut s.client)?;
        patch_application(&mut s.client, &json!({ "ShowTray": true }))?;
        // 1. The hint has not been shown yet
        assert_eq!(first_time_flag(s)?, Some(true));
        // 2. The first close hides the window, shows the toast and clears the flag
        s.client.call("window.close", json!({}))?;
        wait_for(Duration::from_secs(10), "hidden to tray", || {
            (s.client.call("window.state", json!({})).ok()?["visible"] == false).then_some(())
        })?;
        wait_for(Duration::from_secs(10), "tray hint toast", || {
            tray_hint_shown(s).then_some(())
        })?;
        wait_for(Duration::from_secs(10), "the flag cleared", || {
            (first_time_flag(s).ok()? == Some(false)).then_some(())
        })?;
        // 3. The window comes back; the toast is closed; the second close hides without a hint
        s.client.call("tray.click", json!({ "button": "double-click" }))?;
        wait_for(Duration::from_secs(10), "shown again", || {
            (s.client.call("window.state", json!({})).ok()?["visible"] == true).then_some(())
        })?;
        sx_e2e_client::harness::trigger_job(
            &mut s.client,
            "notifications.close_active",
            json!({ "autoHide": true }),
        )?;
        wait_for(Duration::from_secs(10), "toast closed", || {
            (!tray_hint_shown(s)).then_some(())
        })?;
        s.client.call("window.close", json!({}))?;
        wait_for(Duration::from_secs(10), "hidden again", || {
            (s.client.call("window.state", json!({})).ok()?["visible"] == false).then_some(())
        })?;
        // A hidden window never settles (eframe repaints it on a timer), so the absence is polled for a second: the
        // hint of step 2 showed within a few frames of the close
        for _ in 0..10 {
            assert!(!tray_hint_shown(s), "the second close showed the hint again");
            std::thread::sleep(Duration::from_millis(100));
        }
        // 4. Leave the window shown for the next case of this file
        s.client.call("tray.click", json!({ "button": "double-click" }))?;
        wait_for(Duration::from_secs(10), "shown at the end", || {
            (s.client.call("window.state", json!({})).ok()?["visible"] == true).then_some(())
        })?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-APP-20][FS-19-11][S-SHELL-01] a toast raised while the main window is hidden to the tray shows and the app keeps running (BUG found in B4: eframe cannot make a new window while the main one is hidden, so the app ends)
#[test]
fn a_toast_raised_while_the_main_window_is_hidden_to_the_tray_shows_and_the_app_keeps_running() {
    // An app of its own: the bug ends the app, which must not take the other cases of this file with it
    run_test(
        &HIDDEN_TOAST_APP,
        &options(),
        "shell_main_window",
        "toast while hidden",
        |s| {
            when_idle(&mut s.client)?;
            // The first-close hint is out of the way, so the only toast is the one this case raises
            patch_application(
                &mut s.client,
                &json!({ "ShowTray": true, "FirstTimeMinimizeToTray": false }),
            )?;
            s.client.call("window.close", json!({}))?;
            wait_for(Duration::from_secs(10), "hidden to tray", || {
                (s.client.call("window.state", json!({})).ok()?["visible"] == false).then_some(())
            })?;
            // 1. A tip, as the task completion toast is, shows its text
            sx_e2e_client::harness::trigger_job(
                &mut s.client,
                "notifications.show_tip",
                json!({ "text": "Raised while hidden" }),
            )?;
            wait_for(Duration::from_secs(10), "the toast", || {
                let tree = s.client.inspect("toast").ok()?;
                texts_in(&tree)
                    .iter()
                    .any(|t| t == "Raised while hidden")
                    .then_some(())
            })?;
            // 2. The app still answers, and the window is still hidden
            assert_eq!(s.client.call("window.state", json!({}))?["visible"], false);
            // 3. Leave the window shown for the next case of this file
            sx_e2e_client::harness::trigger_job(
                &mut s.client,
                "notifications.close_active",
                json!({ "autoHide": true }),
            )?;
            s.client.call("tray.click", json!({ "button": "double-click" }))?;
            wait_for(Duration::from_secs(10), "shown at the end", || {
                (s.client.call("window.state", json!({})).ok()?["visible"] == true).then_some(())
            })?;
            Ok(())
        },
    )
    .unwrap();
}

/// Covers: [S-SHELL-01] the empty state lists the configured hotkeys, each with the status of its registration ("registered" or "failed")
#[test]
fn s_shell_01_c13_s_shell_01_s01_the_empty_state_lists_the_configured_hotkeys_with_their_status() {
    run_test(
        &APP,
        &options(),
        "shell_main_window",
        "empty state hotkeys",
        |s| {
            when_idle(&mut s.client)?;
            // 1. The hint text of the empty state
            let tree = wait_node(&mut s.client, "s-main-empty")?;
            assert!(
                texts_in(&tree).iter().any(|t| t.contains(
                    "Use a hotkey to capture or upload. Your results will appear here as thumbnails."
                )),
                "{:?}",
                texts_in(&tree)
            );
            // 2. Every configured hotkey is a row with a status
            let tips = wait_for(Duration::from_secs(10), "hotkey tips", || {
                let tree = s.client.inspect("main").ok()?;
                let rows: Vec<String> = tree["nodes"]
                    .as_array()?
                    .iter()
                    .filter(|n| {
                        n["id"]
                            .as_str()
                            .is_some_and(|id| id.starts_with("s-main-hotkey-tip-"))
                    })
                    .map(|n| n["value"].as_str().unwrap_or_default().to_owned())
                    .collect();
                (!rows.is_empty()).then_some(rows)
            })?;
            assert!(
                tips.iter()
                    .all(|status| status == "registered" || status == "failed"),
                "{tips:?}"
            );
            Ok(())
        },
    )
    .unwrap();
}

/// Covers: [FS-19-02][FS-19-10][S-SHELL-03] Tools opens the grid by category; edit mode hides a tool and Finish editing keeps it hidden; switching it back on shows it again
#[test]
fn fs_19_02_fs_19_10_s_shell_03_o1_s_shell_03_c01_tools_opens_the_grid_by_category_edit_mode_hides_a_tool_and_finish_editing_keeps_it_hidden()
 {
    run_test(&APP, &options(), "shell_main_window", "tools edit mode", |s| {
        when_idle(&mut s.client)?;
        default_display(s)?;
        click_node(&mut s.client, "s-main-nav-tools", "left", &[])?;
        // 1. The flyout lists the five categories and the Ruler as a tool without a switch
        let tree = wait_node(&mut s.client, "s-shell-03")?;
        let categories = test_ids_in(&tree)
            .iter()
            .filter(|id| id.starts_with("s-main-tool-category-"))
            .count();
        assert_eq!(categories, 5);
        assert!(node_in(&tree, "s-main-tool-job-ruler").is_some());
        assert!(node_in(&tree, "s-main-tool-switch-job-ruler").is_none());
        // 2. Edit tools: each tool gets a switch; switching the Ruler off and finishing removes it from the grid
        click_node(&mut s.client, "s-main-tools-edit", "left", &[])?;
        let tree = wait_node(&mut s.client, "s-main-tool-switch-job-ruler")?;
        // A visible tool's switch is on
        assert_eq!(
            node_in(&tree, "s-main-tool-switch-job-ruler").unwrap()["toggled"],
            "True"
        );
        click_node(&mut s.client, "s-main-tool-switch-job-ruler", "left", &[])?;
        click_node(&mut s.client, "s-main-tools-edit", "left", &[])?;
        wait_no_node(&mut s.client, "s-main-tool-job-ruler")?;
        // The choice is saved under the original's id
        let personal = s.personal_folder.clone();
        wait_for(Duration::from_secs(10), "Ruler hidden on disk", || {
            let config = sx_e2e_client::harness::read_application_config(&personal).ok()??;
            let hidden = config["HiddenTools"].as_array()?.clone();
            hidden.contains(&json!("MainMenuBuilder_Ruler")).then_some(())
        })?;
        // 3. Back on: the switch of a hidden tool is on its off side, and the tool returns after finishing
        click_node(&mut s.client, "s-main-tools-edit", "left", &[])?;
        let tree = wait_node(&mut s.client, "s-main-tool-switch-job-ruler")?;
        assert_eq!(
            node_in(&tree, "s-main-tool-switch-job-ruler").unwrap()["toggled"],
            "False"
        );
        click_node(&mut s.client, "s-main-tool-switch-job-ruler", "left", &[])?;
        click_node(&mut s.client, "s-main-tools-edit", "left", &[])?;
        wait_node(&mut s.client, "s-main-tool-job-ruler")?;
        wait_for(Duration::from_secs(10), "Ruler shown on disk", || {
            let config = sx_e2e_client::harness::read_application_config(&personal).ok()??;
            let hidden = config["HiddenTools"].as_array()?.clone();
            (!hidden.contains(&json!("MainMenuBuilder_Ruler"))).then_some(())
        })?;
        Ok(())
    })
    .unwrap();
}

/// Hides the main window of `s` to the tray (closing hides when the tray is on), waits until it is hidden and sets the
/// pipeline to the base settings (save only, the name `shot`, no toast or sound).
fn hide_to_tray(s: &mut Session) -> Result<(), String> {
    when_idle(&mut s.client)?;
    // The first-close hint toast is off: a toast would open a window of its own over the hidden main window
    patch_application(
        &mut s.client,
        &json!({ "ShowTray": true, "FirstTimeMinimizeToTray": false }),
    )?;
    s.client.call("window.close", json!({}))?;
    wait_for(Duration::from_secs(10), "the main window to hide", || {
        (s.client.call("window.state", json!({})).ok()?["visible"] == false).then_some(())
    })?;
    configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))
}

/// Waits until `ready` holds for the app, and fails at once when the app stops answering (it ended): a hidden main window
/// never settles (eframe repaints it on a timer), so `when_idle` cannot tell "done" here and the app is polled instead.
fn wait_unsettled(
    s: &mut Session,
    what: &str,
    mut ready: impl FnMut(&mut Session) -> bool,
) -> Result<(), String> {
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    // Poll until the wanted state, the end of the app or the deadline
    loop {
        // The app must still answer; a dead one closes the connection
        s.client
            .call("window.state", json!({}))
            .map_err(|e| format!("the app stopped answering while waiting for {what}: {e}"))?;
        // The wanted state is there
        if ready(s) {
            return Ok(());
        }
        // Out of time
        if std::time::Instant::now() > deadline {
            return Err(format!("Timed out waiting for {what}"));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Waits until the capture of this step is on disk.
fn wait_saved_capture(s: &mut Session) -> Result<(), String> {
    wait_unsettled(s, "the saved capture", |s| {
        !saved_names(&s.personal_folder).is_empty()
    })
}

/// One capture with the main window hidden to the tray, on an app of its own: a step that ends the app must not take the
/// next one with it. `capture` runs the capture and waits for what it shows; afterwards the app must still answer and the
/// capture must be on disk as `shot.png`. A failure carries the last lines of the app's log (how the app ended).
fn capture_from_the_tray(capture: impl FnOnce(&mut Session) -> Result<(), String>) -> Result<(), String> {
    let mut s = Session::start(&capture_options())?;
    let outcome = hide_to_tray(&mut s)
        .and_then(|()| capture(&mut s))
        .and_then(|()| {
            // The app still answers
            s.client.call("window.state", json!({}))?;
            // The capture is on disk, exactly the one of this step
            let saved = saved_names(&s.personal_folder);
            // Anything else (no file, or a second one) is a failure of the step
            if saved == ["shot.png"] {
                Ok(())
            } else {
                Err(format!("the saved files are {saved:?}, not [\"shot.png\"]"))
            }
        });
    // A step that ended the app says how in the log
    outcome.map_err(|error| format!("{error}\n--- app log (tail) ---\n{}", s.log_tail(6)))
}

/// Captures the first display with the region overlay: opens it, drags a rectangle and waits for the saved file.
fn region_capture_with_a_drag(s: &mut Session) -> Result<(), String> {
    let overlay = "region-overlay-1";
    let settings = json!({ "UseDefaultAfterCaptureJob": false, "AfterCaptureJob": "SaveImageToFile" });
    trigger_job(&mut s.client, "capture.region", json!({ "settings": settings }))?;
    // The overlay publishes its state as the root node `s-cap-01` once it is drawn
    wait_unsettled(s, "the region overlay", |s| {
        s.client
            .inspect(overlay)
            .is_ok_and(|tree| test_ids_in(&tree).iter().any(|i| i == "s-cap-01"))
    })?;
    // The first 500 ms after the overlay appears ignore input
    std::thread::sleep(Duration::from_millis(700));
    // A quick drag saves the dragged rectangle on release
    s.client.call(
        "ui.drag",
        json!({ "from": { "x": 50.0, "y": 40.0 }, "to": { "x": 150.0, "y": 120.0 }, "viewport": overlay }),
    )?;
    wait_saved_capture(s)
}

/// Covers: [F-CAP-01][FS-05-01][F-RGN-04][FS-05-03][F-APP-20][FS-19-11][S-SHELL-01] a capture taken while the main window is hidden to the tray saves the file and the app keeps running
/// Ported: new case (the main use of ShareX is a hotkey capture while the app sits in the tray; `$TS` captures from the tray;
/// CLAUDE.md core rule 2: never lose a capture)
/// Was red until fixed: the app exited with code 101 ("egui backend is implemented incorrectly - the user callback was never
/// called") when a capture opened a window of its own while the main window was hidden (fixed 2026-12-11 with
/// `sx_ui_kit::viewport::show_immediate`). Each step runs on its own app, so every step reports its own result instead of the
/// first death hiding the others.
#[test]
fn a_capture_while_the_main_window_is_hidden_to_the_tray_saves_the_file_and_the_app_keeps_running() {
    let mut problems: Vec<String> = Vec::new();
    // 1. Fullscreen, Save only: the capture opens no window of its own
    if let Err(error) = capture_from_the_tray(|s| {
        start_capture(&mut s.client, "SaveImageToFile")?;
        wait_saved_capture(s)
    }) {
        problems.push(format!("1. fullscreen, SaveImageToFile: {error}"));
    }
    // 2. Fullscreen with the after-capture window: it opens, Continue saves
    if let Err(error) = capture_from_the_tray(|s| {
        start_capture(&mut s.client, "ShowAfterCaptureWindow, SaveImageToFile")?;
        // The window opens over the hidden main window
        wait_unsettled(s, "the after-capture window", |s| {
            s.client
                .inspect("after-capture")
                .is_ok_and(|tree| test_ids_in(&tree).iter().any(|i| i == "s-pipe-after-continue"))
        })?;
        s.client.call(
            "ui.clickId",
            json!({ "viewport": "after-capture", "id": "s-pipe-after-continue" }),
        )?;
        wait_saved_capture(s)
    }) {
        problems.push(format!(
            "2. fullscreen, ShowAfterCaptureWindow + SaveImageToFile: {error}"
        ));
    }
    // 3. Region: the overlay opens over the hidden main window and a drag saves the rectangle
    if let Err(error) = capture_from_the_tray(region_capture_with_a_drag) {
        problems.push(format!("3. region with a drag: {error}"));
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

/// The middle of the node `id` of the main window, in points.
fn middle_of(s: &mut Session, id: &str) -> Result<(f64, f64), String> {
    let tree = s.client.inspect("main")?;
    let node = node_in(&tree, id).ok_or_else(|| format!("no node {id}"))?;
    let edge = |i: usize| node["bounds"][i].as_f64().unwrap_or(f64::NAN);
    Ok((f64::midpoint(edge(0), edge(2)), f64::midpoint(edge(1), edge(3))))
}

/// One pointer event of the main window.
fn pointer(s: &mut Session, action: &str, (x, y): (f64, f64)) -> Result<(), String> {
    let params = json!({ "action": action, "x": x, "y": y, "viewport": "main" });
    s.client.call("ui.pointer", params).map(|_| ())
}

/// Moves the pointer in a straight line from `from` to `to`, as a hand does.
fn glide(s: &mut Session, from: (f64, f64), to: (f64, f64)) -> Result<(), String> {
    // Twelve steps, so every row on the way is crossed
    for step in 1..=12 {
        let part = f64::from(step) / 12.0;
        let at = (from.0 + (to.0 - from.0) * part, from.1 + (to.1 - from.1) * part);
        pointer(s, "move", at)?;
        // About the pace of a mouse
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok(())
}

/// Covers: [S-SHELL-02][F-UI-06] owner review 2026-12-28 #10: every Destinations list is reached by a slanted mouse path, and the click
/// saves the uploader under the pointer and no other
#[test]
fn a_mouse_path_across_the_menu_chooses_the_uploader_it_ends_on() {
    run_test(
        &APP,
        &options(),
        "shell_main_window",
        "destinations by mouse",
        |s| {
            when_idle(&mut s.client)?;
            // One uploader per list, some rows below the row that opens the list
            for (kind, member, name) in [
                ("image", "ImageDestination", "Chevereto"),
                ("text", "TextDestination", "Hastebin"),
                ("file", "FileDestination", "OwnCloud"),
                ("shortener", "URLShortenerDestination", "VURL"),
                ("sharing", "URLSharingServiceDestination", "LinkedIn"),
            ] {
                let personal = s.personal_folder.clone();
                let saved = move || {
                    let config = sx_e2e_client::harness::read_application_config(&personal).ok()??;
                    Some(config["DefaultTaskSettings"].clone())
                };
                let before = saved().unwrap_or_default();
                // 1. The menu opens by a click
                let nav = middle_of(s, "s-main-nav-destinations")?;
                pointer(s, "move", nav)?;
                pointer(s, "down", nav)?;
                pointer(s, "up", nav)?;
                // 2. Straight to the list, over the navigation entries below
                let list = middle_of(s, &format!("s-main-menu-destinations-{kind}"))?;
                glide(s, nav, list)?;
                // 3. The list opens once the pointer rests on its row, then straight to the uploader over the rows of the other lists
                let uploader = format!("s-main-menu-destination-{kind}-{}", name.to_lowercase());
                let row = wait_for(Duration::from_secs(5), &format!("the {kind} list"), || {
                    middle_of(s, &uploader).ok()
                })?;
                glide(s, list, row)?;
                pointer(s, "down", row)?;
                pointer(s, "up", row)?;
                // 4. That uploader is saved, and the other lists keep theirs
                let now = wait_for(Duration::from_secs(10), &format!("{name} saved"), || {
                    saved().filter(|c| c[member] == name)
                })?;
                // Every list but the chosen one, which has the new name
                for other in [
                    "ImageDestination",
                    "TextDestination",
                    "FileDestination",
                    "URLShortenerDestination",
                    "URLSharingServiceDestination",
                ] {
                    // A member that was not in the file yet has nothing to compare with
                    if other != member && before[other].is_string() {
                        assert_eq!(now[other], before[other], "{other} changed with {member}");
                    }
                }
            }
            Ok(())
        },
    )
    .unwrap();
}

/// The toasts raised so far.
fn tips_shown(s: &mut Session) -> Option<u64> {
    let state = s.client.call("state.inspect", json!({})).ok()?;
    state["slices"]
        .as_object()?
        .values()
        .find_map(|slice| slice["shown"].as_u64())
}

/// Covers: [F-UI-06][F-UI-07] owner review 2026-12-28 #11: choosing an uploader that is not set up says so in a toast, from the main window
/// and from the tray, also for the file host behind "File uploader"; an uploader that needs nothing raises no toast
#[test]
fn choosing_an_uploader_that_is_not_set_up_raises_a_toast() {
    run_test(
        &APP,
        &options(),
        "shell_main_window",
        "destination not set up",
        |s| {
            when_idle(&mut s.client)?;
            const NOT_SET_UP: (&str, &str) = ("is not set up", "Open Destination settings to set it up.");
            const NO_KEY: (&str, &str) = (
                "cannot be used yet",
                "This build has no application key for this service yet. Choose another one.",
            );
            let says = |s: &mut Session, name: &str, (what, text): (&str, &str)| {
                // Both lines as they are drawn: a line that was cut ends in "…" and does not match
                let lines = [format!("{name} {what}"), text.to_owned()];
                wait_for(
                    Duration::from_secs(10),
                    &format!("the toast about {name}"),
                    || {
                        let tree = s.client.inspect("toast").ok()?;
                        let drawn = texts_in(&tree);
                        (lines.iter().all(|l| drawn.contains(l)) && !drawn.iter().any(|t| t.ends_with('…')))
                            .then_some(())
                    },
                )
            };
            let choose = |s: &mut Session, kind: &str, name: &str| -> Result<(), String> {
                // The navigation entry, the list, then the uploader
                for id in [
                    "s-main-nav-destinations".to_owned(),
                    format!("s-main-menu-destinations-{kind}"),
                    format!("s-main-menu-destination-{kind}-{name}"),
                ] {
                    wait_for(Duration::from_secs(5), &id, || middle_of(s, &id).ok())?;
                    s.client
                        .call("ui.clickId", json!({ "id": id, "viewport": "main" }))?;
                }
                Ok(())
            };
            // 1. A host with its own settings
            choose(s, "image", "chevereto")?;
            says(s, "Chevereto", NOT_SET_UP)?;
            // Imgur uploads without an account, but not without the key of the application
            choose(s, "image", "imgur")?;
            says(s, "Imgur", NO_KEY)?;
            // 2. "File uploader": the toast names the host behind it
            choose(s, "image", "fileuploader")?;
            says(s, "Dropbox", NO_KEY)?;
            // 3. The tray runs the same choice
            s.client
                .call("tray.pick", json!({ "id": "destination:shortener:YOURLS" }))?;
            says(s, "yourls.org", NOT_SET_UP)?;
            // 4. Paste2 needs no account: it is saved and no toast is raised
            let before = tips_shown(s);
            assert!(before.is_some_and(|count| count >= 4), "{before:?}");
            choose(s, "text", "paste2")?;
            let personal = s.personal_folder.clone();
            wait_for(Duration::from_secs(10), "Paste2 saved", || {
                let config = sx_e2e_client::harness::read_application_config(&personal).ok()??;
                (config["DefaultTaskSettings"]["TextDestination"] == "Paste2").then_some(())
            })?;
            when_idle(&mut s.client)?;
            assert_eq!(tips_shown(s), before);
            Ok(())
        },
    )
    .unwrap();
}
