//! The application settings window of R5-13 (S-SET-01, F-UI-18) in the running app, driven through the control channel.
//!
//! The window opens from the tray menu's "Application settings..." row and is drawn in its own viewport. The page model,
//! the rules and every control's reported action are covered by the unit tests in
//! `features/core/settings/tests/ui_ported.rs`; here the registered window is checked end to end.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::when_idle;
use sx_e2e_client::screens::test_ids_in;
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

/// The app launch of this file.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// The id of the first tray row (at any depth) with this label.
fn row_id(rows: &Value, label: &str) -> Option<String> {
    // Depth-first over the rows and their children
    rows.as_array()?.iter().find_map(|row| {
        // A row with the label wins; otherwise look inside its children
        if row["label"] == label {
            row["id"].as_str().map(str::to_owned)
        } else {
            row_id(&row["children"], label)
        }
    })
}

/// Opens the settings window from the tray menu and waits until it draws.
fn open_settings(s: &mut Session) -> Result<Value, String> {
    when_idle(&mut s.client)?;
    let menu = s.client.call("tray.menu", json!({}))?;
    let id = row_id(&menu["items"], "Application settings...").ok_or("no settings row in the tray menu")?;
    s.client.call("tray.pick", json!({ "id": id }))?;
    // The window appears within a few frames
    sx_e2e_client::harness::wait_for(Duration::from_secs(10), "the settings window", || {
        s.client
            .inspect("settings")
            .ok()
            .filter(|tree| test_ids_in(tree).iter().any(|i| i == "s-control-showtray"))
    })
}

/// Covers: [S-SET-01][F-UI-18] the tray row opens the window on the General page with its pages listed
#[test]
fn the_tray_row_opens_the_settings_window_on_the_general_page() {
    run_test(&APP, &options(), "settings_window", "opens", |s| {
        // 1. Open it from the tray
        let tree = open_settings(s)?;
        let ids = test_ids_in(&tree);
        // 2. The General page's controls are there
        for id in ["s-control-showtray", "s-control-silentrun", "s-control-language"] {
            assert!(ids.iter().any(|i| i == id), "{id} in {ids:?}");
        }
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SET-01][F-UI-18][F-SET-01] a check box change is written to ApplicationConfig.json
#[test]
fn a_checkbox_change_is_saved_to_the_application_config() {
    run_test(&APP, &options(), "settings_window", "checkbox", |s| {
        // 1. Open the window; the tray icon starts on
        open_settings(s)?;
        // The click needs settled bounds: the window has just opened
        when_idle(&mut s.client)?;
        // 2. Clicking the check box turns the setting off
        s.client.call(
            "ui.clickId",
            json!({ "id": "s-control-showtray", "viewport": "settings" }),
        )?;
        // 3. The save follows after a pause; the stored flag is false
        let folder = s.personal_folder.clone();
        sx_e2e_client::harness::wait_for(Duration::from_secs(15), "ShowTray saved as false", || {
            let config = sx_e2e_client::harness::read_application_config(&folder)
                .ok()
                .flatten()?;
            (config["ShowTray"] == json!(false)).then_some(())
        })?;
        Ok(())
    })
    .unwrap();
}
