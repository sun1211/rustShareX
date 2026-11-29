//! Port of `$TS` `apps/desktop/e2e/shell-main-window.test.ts` (S-SHELL-01..03, F-UI-08..11, FS-19-*).
//!
//! The chrome (size, title), the theme toggle and the pin, the navigation list and its submenus, the upload-disabled
//! gating, the after-capture checkbox, the tiles (title, picture, selection) and the tile context menu run against the
//! real window; captures come from the fake display fixture. What still has no test (the Tools edit mode, the drop
//! overlay and OS drag, the tile combine, the shortcuts that open the editor and pin windows, the close-to-tray toast)
//! is listed in `E2E-REPORT.md` with its `$TS` name and the step that adds it.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{wait_for, when_idle};
use sx_e2e_client::main_window::{
    capture_tiles, click_node, node_in, patch_application, selected_ids, tasks_of, tile_ids, wait_no_node,
    wait_node,
};
use sx_e2e_client::pipeline::read_clipboard;
use sx_e2e_client::png::{decode_png, pixel_at};
use sx_e2e_client::screens::{test_ids_in, texts_in, top_of};
use sx_e2e_client::session::{FileSession, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

/// The app launch of this file.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

static CAPTURE_APP: FileSession = OnceLock::new();

/// The app with the one-display fixture as its screen (the tile cases).
fn capture_options() -> SessionOptions {
    let layout = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/display-layouts/single")
        .canonicalize()
        .expect("the fixture folder exists");
    SessionOptions {
        env: vec![(
            "SHAREX_E2E_FAKE_CAPTURE".to_owned(),
            layout.to_string_lossy().into_owned(),
        )],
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
        s.client.click_id("s-main-nav-capture")?;
        assert!(test_ids_in(&s.client.inspect("main")?).contains(&"s-main-menu-job-printscreen".to_owned()));
        s.client.call("ui.key", json!({"key": "Escape"}))?;
        s.client.settle(std::time::Duration::from_secs(5))?;
        // 4. Debug lists the log and the five test uploads: at least six entries
        let before: BTreeSet<String> = test_ids_in(&s.client.inspect("main")?).into_iter().collect();
        s.client.click_id("s-main-nav-debug")?;
        let after: BTreeSet<String> = test_ids_in(&s.client.inspect("main")?).into_iter().collect();
        let opened = after
            .difference(&before)
            .filter(|id| id.starts_with("s-main-menu-"))
            .count();
        assert!(
            opened >= 6,
            "{opened} debug entries: {:?}",
            after.difference(&before)
        );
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
            assert_eq!(selected_ids(&s.client.inspect("main")?), [a.clone()]);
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
            // 1. The top level, in the order of `$TS` (dividers have no row)
            let top: Vec<String> = tree["nodes"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|n| n["id"].as_str())
                .filter_map(|id| id.strip_prefix("s-main-menu-"))
                .filter(|id| !id.starts_with("sep"))
                // The nested rows of Open and Copy are not drawn until their submenu opens
                .map(str::to_owned)
                .collect();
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
