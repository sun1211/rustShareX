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
