//! Port of `$TS` `apps/desktop/e2e/shell-tray-menu.test.ts` (S-SHELL-04, S-NEW-05, F-UI-01/02/03/06/12/13/14).
//!
//! The tray menu is read through the `tray.menu` control method (the rows the OS tray shows; separators have no
//! row) and chosen through `tray.pick`. The first case checks what the Rust tray offers today: its entries in the
//! design order and the Capture submenu; the `$TS` labels it cannot match yet (Recent items, "..." suffixes,
//! separators, Monitor display names) are listed in the report. Cases that need the native icon state, the left and
//! middle click actions, Recent items, the upload-disabled setting, the windows the commands open, the settings
//! round trip of the checkboxes, the macOS application menu or the Dock menu keep their `$TS` names and stay
//! `#[ignore]` with the step that adds what they observe.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::sync::OnceLock;
use sx_e2e_client::harness::when_idle;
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
                "Open screenshots folder",
                "History",
                "Image history",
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

/// Covers: [S-SHELL-04][F-UI-01] commands open their windows, the folder and the toolbar
#[test]
#[ignore = "the windows the commands open (settings, history, toolbar) are not registered yet (settings R5-13 and R5-14, history R7-14, actions toolbar R9-07)"]
fn s_shell_04_m08_m16_s_shell_04_m19_s_shell_04_m20_commands_open_their_windows_the_folder_and_the_toolbar() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-UI-06] a checkbox and a destination radio change the default task settings
#[test]
#[ignore = "the after-capture and destination menu actions have no intent that writes the default task settings yet (R5-09 follow-up)"]
fn f_ui_06_s_shell_04_m05_s_shell_04_m07_a_checkbox_and_a_destination_radio_change_the_default_task_settings()
{
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SHELL-04][F-HK-11] Disable hotkeys turns into Enable hotkeys and back
#[test]
#[ignore = "the Disable hotkeys action has no intent and the tray is not rebuilt on a hotkey state change yet (B-18)"]
fn s_shell_04_m11_s_shell_04_s03_disable_hotkeys_turns_into_enable_hotkeys_and_back() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [FS-19-02] with uploads disabled the upload entries are disabled, not removed
#[test]
#[ignore = "the DisableUpload setting is not part of the main window's menu data yet (R5-09 follow-up)"]
fn fs_19_02_s_shell_04_s01_with_uploads_disabled_the_upload_entries_are_disabled_not_removed() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SHELL-04] Recent items lists the last task with Copy and Open
#[test]
#[ignore = "the tray has no Recent items entry and no task to list yet (needs the capture fake R5-10 and a Recent items entry, R5-09 follow-up)"]
fn s_shell_04_m18_recent_items_lists_the_last_task_with_copy_and_open() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-UI-12][FS-19-08][F-TASK-09][FS-07-06] the icon shows with tooltip ShareX, the white variant follows the setting, progress shows while a task runs
#[test]
#[ignore = "the native tray icon state (tooltip, variant, progress) has no observation method yet (R5-09 follow-up: tray state)"]
fn f_ui_12_fs_19_08_f_task_09_fs_07_06_s_shell_04_c01_s_shell_04_s02_the_icon_shows_with_tooltip_sharex_the_white_variant_follows_the_setting_progress_shows_while_a_task_runs()
 {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-UI-13] left click runs TrayLeftClickAction, middle click TrayMiddleClickAction
#[test]
#[ignore = "the tray has no middle click and TrayLeftClickAction is not read yet (R5-09 follow-up)"]
fn f_ui_13_s_shell_04_c02_left_click_runs_trayleftclickaction_middle_click_traymiddleclickaction() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SHELL-04] ShowTray off removes the icon; the main window stays reachable
#[test]
#[ignore = "the tray icon's visibility has no observation method yet (R5-09 follow-up: tray state)"]
fn s_shell_04_p1_showtray_off_removes_the_icon_the_main_window_stays_reachable() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-NEW-05][FS-19-12] the menu bar has ShareX, File, Edit, Capture, Tools, Window and Help
#[test]
#[ignore = "the macOS application menu is a model only; it is not installed on the NSMenu yet (R5-09 follow-up)"]
fn s_new_05_o1_s_new_05_m01_m07_s_new_05_n1_the_menu_bar_has_sharex_file_edit_capture_tools_window_and_help()
{
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-NEW-05][FS-19-12] About ShareX opens the About window; Help items open the web pages
#[test]
#[ignore = "the macOS application menu is a model only and the About window is not registered yet (R5-09 follow-up, About window R5-15)"]
fn s_new_05_m01_s_new_05_m07_about_sharex_opens_the_about_window_help_items_open_the_web_pages() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-NEW-05][FS-19-12] the Dock menu offers the quick commands; Open history opens the history window
#[test]
#[ignore = "the Dock menu is a model only; it is not installed on the Dock yet (R5-09 follow-up)"]
fn s_new_05_m08_the_dock_menu_offers_the_quick_commands_open_history_opens_the_history_window() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-NEW-05][FS-19-12] a Dock icon click (activate) shows the hidden main window
#[test]
#[ignore = "an activate event cannot be sent to the app by the control channel yet (R5-09 follow-up)"]
fn s_new_05_c01_a_dock_icon_click_activate_shows_the_hidden_main_window() {
    panic!("not ported yet: see the ignore reason");
}
