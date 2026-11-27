//! The task settings and hotkey settings windows of R5-14 (B-17; S-SET-02, S-SET-02a, S-SET-03) in the running app.
//!
//! Both windows open from the main window's navigation and are drawn in their own viewports. The page model, the rules
//! and every editor's reported action are covered by the unit tests in `features/domain/workflows/tests/`; here the
//! registered windows are checked end to end, down to the settings file.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{read_application_config, wait_for, when_idle};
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

/// Opens a settings window from the main navigation and waits until `marker` is drawn in it.
fn open_window(s: &mut Session, nav: &str, viewport: &str, marker: &str) -> Result<Value, String> {
    when_idle(&mut s.client)?;
    s.client.click_id(nav)?;
    // The window appears within a few frames
    wait_for(Duration::from_secs(10), &format!("the {viewport} window"), || {
        s.client
            .inspect(viewport)
            .ok()
            .filter(|tree| test_ids_in(tree).iter().any(|i| i == marker))
    })
}

/// Clicks a widget of a viewport by its accessibility id, then waits for the app to settle.
fn click(s: &mut Session, viewport: &str, id: &str) -> Result<(), String> {
    s.client
        .call("ui.clickId", json!({ "id": id, "viewport": viewport }))?;
    s.client.settle(Duration::from_secs(5))
}

/// Types into a field of a viewport; the id focuses the field first.
fn type_into(s: &mut Session, viewport: &str, id: &str, text: &str) -> Result<(), String> {
    s.client
        .call("ui.text", json!({ "id": id, "viewport": viewport, "text": text }))?;
    s.client.settle(Duration::from_secs(5))
}

/// Whether a viewport draws the widget.
fn has(s: &mut Session, viewport: &str, id: &str) -> bool {
    s.client
        .inspect(viewport)
        .is_ok_and(|tree| test_ids_in(&tree).iter().any(|i| i == id))
}

/// Covers: [S-SET-03][F-UI-19][F-HK-01] the main navigation opens the hotkey settings window with its list
#[test]
fn the_navigation_opens_the_hotkey_settings_window() {
    run_test(&APP, &options(), "settings_task_hotkey", "hotkeys", |s| {
        // 1. The window opens with the buttons of its list
        let tree = open_window(
            s,
            "s-main-nav-window-hotkey-settings",
            "hotkey-settings",
            "s-hotkeys-add",
        )?;
        let ids = test_ids_in(&tree);
        // 2. The toolbar of the list is there
        for id in ["s-hotkeys-add", "s-hotkeys-reset"] {
            assert!(ids.iter().any(|i| i == id), "{id} in {ids:?}");
        }
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SET-03][F-UI-19][F-HK-01] adding a hotkey adds a row that the window then lists
#[test]
fn adding_a_hotkey_lists_a_new_row() {
    run_test(&APP, &options(), "settings_task_hotkey", "add", |s| {
        // 1. Open the window
        open_window(
            s,
            "s-main-nav-window-hotkey-settings",
            "hotkey-settings",
            "s-hotkeys-add",
        )?;
        when_idle(&mut s.client)?;
        // 2. Add a row
        click(s, "hotkey-settings", "s-hotkeys-add")?;
        // 3. The row's chooser and job buttons are drawn
        wait_for(Duration::from_secs(10), "the new hotkey row", || {
            has(s, "hotkey-settings", "s-hotkeys-job-0").then_some(())
        })?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SET-02][F-UI-19][F-WF-04] the main navigation opens the task settings window on the first page
#[test]
fn the_navigation_opens_the_task_settings_window() {
    run_test(&APP, &options(), "settings_task_hotkey", "task window", |s| {
        // 1. The window opens with its page tree
        let tree = open_window(
            s,
            "s-main-nav-window-task-settings",
            "task-settings",
            "s-task-nav",
        )?;
        let ids = test_ids_in(&tree);
        // 2. The page tree and its search box are there (the page on show depends on the earlier cases of the file)
        for id in ["s-task-nav-search", "s-task-nav-tree"] {
            assert!(ids.iter().any(|i| i == id), "{id} in {ids:?}");
        }
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SET-02a][F-UI-19][F-ACT-01] the action editor validates, asks for approval (RF-24) and saves the program
#[test]
fn the_action_editor_saves_a_program_after_approval() {
    run_test(&APP, &options(), "settings_task_hotkey", "action editor", |s| {
        // 1. Open the window on the Actions page
        open_window(
            s,
            "s-main-nav-window-task-settings",
            "task-settings",
            "s-task-nav",
        )?;
        when_idle(&mut s.client)?;
        // The tree is long: the search box narrows it to the page
        type_into(s, "task-settings", "s-task-nav-search", "Actions")?;
        click(s, "task-settings", "t-actions")?;
        wait_for(Duration::from_secs(10), "the Actions page", || {
            has(s, "task-settings", "s-program-add").then_some(())
        })
        .map_err(|e| {
            format!(
                "{e}: {:?}",
                s.client
                    .inspect("task-settings")
                    .map(|t| sx_e2e_client::screens::texts_in(&t))
            )
        })?;
        // 2. Add opens the editor; saving it empty shows the name error and keeps it open
        click(s, "task-settings", "s-program-add")?;
        click(s, "task-settings", "s-sset02a-save")?;
        assert!(has(s, "task-settings", "s-sset02a-save"));
        // 3. A name and a path make it valid
        type_into(s, "task-settings", "s-program-name", "Touch")?;
        type_into(s, "task-settings", "s-program-path", "/usr/bin/touch")?;
        click(s, "task-settings", "s-sset02a-save")?;
        // 4. A new program waits for the user's approval before it is saved
        wait_for(Duration::from_secs(10), "the approval dialog", || {
            has(s, "task-settings", "s-approve-allow").then_some(())
        })?;
        click(s, "task-settings", "s-approve-allow")?;
        // 5. The stored default task settings now hold the program
        let folder = s.personal_folder.clone();
        wait_for(Duration::from_secs(15), "the program saved", || {
            let config = read_application_config(&folder).ok().flatten()?;
            let list = config["DefaultTaskSettings"]["ExternalPrograms"].as_array()?;
            list.iter().any(|p| p["Name"] == "Touch").then_some(())
        })?;
        Ok(())
    })
    .unwrap();
}
