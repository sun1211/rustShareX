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
            .filter(|tree| test_ids_in(tree).iter().any(|i| i == "s-settings-nav"))
    })?;
    // The window is shared by the tests of this file: every opening starts on the General page
    s.client.call(
        "ui.clickText",
        json!({ "text": "General", "viewport": "settings" }),
    )?;
    sx_e2e_client::harness::wait_for(Duration::from_secs(10), "the General page", || {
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

/// Opens a page of the settings window through its navigation entry and waits for a control of that page.
fn open_page(s: &mut Session, page: &str, control: &str) -> Result<Value, String> {
    open_settings(s)?;
    when_idle(&mut s.client)?;
    // The navigation entry is found by its text: the tree rows carry no test id
    s.client
        .call("ui.clickText", json!({ "text": page, "viewport": "settings" }))?;
    sx_e2e_client::harness::wait_for(Duration::from_secs(10), &format!("the {page} page"), || {
        s.client
            .inspect("settings")
            .ok()
            .filter(|tree| test_ids_in(tree).iter().any(|i| i == control))
    })
}

/// Covers: [F-SET-14][F-SET-15][F-SET-16] the backup buttons open the backup dialog for the chosen operation
#[test]
fn the_export_button_opens_the_backup_dialog_and_close_closes_it() {
    run_test(&APP, &options(), "settings_window", "backup-dialog", |s| {
        // 1. The Settings page has the export button
        open_page(s, "Settings", "s-control-export")?;
        when_idle(&mut s.client)?;
        // 2. Pressing it opens the dialog in its own window
        s.client.call(
            "ui.clickId",
            json!({ "id": "s-control-export", "viewport": "settings" }),
        )?;
        let dialog = sx_e2e_client::harness::wait_for(Duration::from_secs(10), "the backup dialog", || {
            s.client
                .inspect("backup-dialog")
                .ok()
                .filter(|tree| test_ids_in(tree).iter().any(|i| i == "s-backup-run"))
        })?;
        let ids = test_ids_in(&dialog);
        // 3. An export offers the two choices and the run button
        for id in [
            "s-backup-settings",
            "s-backup-history",
            "s-backup-run",
            "s-backup-close",
        ] {
            assert!(ids.iter().any(|i| i == id), "{id} in {ids:?}");
        }
        // 4. Close closes the window again
        s.client.call(
            "ui.clickId",
            json!({ "id": "s-backup-close", "viewport": "backup-dialog" }),
        )?;
        sx_e2e_client::harness::wait_for(Duration::from_secs(10), "the dialog to close", || {
            s.client
                .inspect("backup-dialog")
                .ok()
                .filter(|tree| !test_ids_in(tree).iter().any(|i| i == "s-backup-run"))
                .map(|_| ())
                .or_else(|| s.client.inspect("backup-dialog").is_err().then_some(()))
        })?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-SET-20] "Import from ShareX..." opens the import wizard on its first step
#[test]
fn the_import_existing_button_opens_the_wizard() {
    run_test(&APP, &options(), "settings_window", "wizard", |s| {
        open_page(s, "Settings", "s-control-importexisting")?;
        when_idle(&mut s.client)?;
        s.client.call(
            "ui.clickId",
            json!({ "id": "s-control-importexisting", "viewport": "settings" }),
        )?;
        // The wizard offers a folder picker and the backup alternative
        let tree = sx_e2e_client::harness::wait_for(Duration::from_secs(10), "the import wizard", || {
            s.client
                .inspect("import-wizard")
                .ok()
                .filter(|tree| test_ids_in(tree).iter().any(|i| i == "s-import-browse"))
        })?;
        let ids = test_ids_in(&tree);
        // Both wizard controls must be on screen
        for id in ["s-import-sxb", "s-import-cancel"] {
            assert!(ids.iter().any(|i| i == id), "{id} in {ids:?}");
        }
        Ok(())
    })
    .unwrap();
}

/// Clicks a control of the settings window.
fn click(s: &mut Session, id: &str) -> Result<Value, String> {
    s.client
        .call("ui.clickId", json!({ "id": id, "viewport": "settings" }))
}

/// Right-clicks the middle of a control, which opens its context menu.
fn right_click(s: &mut Session, id: &str) -> Result<(), String> {
    let tree = s.client.inspect("settings")?;
    let (x, y) = sx_e2e_client::main_window::center_of(&tree, id)?;
    s.client.call(
        "ui.click",
        json!({ "x": x, "y": y, "button": "right", "viewport": "settings" }),
    )?;
    s.client.settle(Duration::from_secs(5))
}

/// Waits until the settings window shows a control.
fn wait_control(s: &mut Session, id: &str) -> Result<Value, String> {
    sx_e2e_client::harness::wait_for(Duration::from_secs(10), id, || {
        s.client
            .inspect("settings")
            .ok()
            .filter(|tree| test_ids_in(tree).iter().any(|i| i == id))
    })
}

/// Covers: [F-INT-05][FS-18-05][UI-F-9-01] the Integration page lists the OS integrations as switches: on a Mac the three rows of the
/// old page (Start ShareX, Chrome, Firefox) with a store button on the two browser rows; the other systems keep the platform's five
#[test]
fn the_integration_page_lists_the_os_integrations() {
    run_test(&APP, &options(), "settings_window", "integrations", |s| {
        let tree = open_page(s, "Integration", "s-integration-startup-toggle")?;
        let ids = test_ids_in(&tree);
        // The rows of this OS
        let (rows, absent): (&[&str], &[&str]) = if cfg!(target_os = "macos") {
            (
                &["startup", "chrome", "firefox"],
                &["shellverbs", "sendto", "fileassociations", "nativemessaging"],
            )
        } else {
            (
                &[
                    "startup",
                    "shellverbs",
                    "sendto",
                    "fileassociations",
                    "nativemessaging",
                ],
                &[],
            )
        };
        // Every row the OS lists has its switch
        for row in rows {
            let id = format!("s-integration-{row}-toggle");
            assert!(ids.contains(&id), "{id} in {ids:?}");
        }
        // The rows of the other systems are not drawn
        for row in absent {
            let id = format!("s-integration-{row}-toggle");
            assert!(!ids.contains(&id), "{id} in {ids:?}");
        }
        // The browser rows have their store button (a Mac)
        if cfg!(target_os = "macos") {
            // Each browser row's button
            for id in ["s-integration-chrome-store", "s-integration-firefox-store"] {
                assert!(ids.iter().any(|i| i == id), "{id} in {ids:?}");
            }
        }
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SET-01][F-SET-14] the thumbnail size editor is on the Main window page and its value is saved
#[test]
fn the_thumbnail_size_editor_is_shown_and_its_value_is_saved() {
    run_test(&APP, &options(), "settings_window", "thumbnail", |s| {
        // 1. The editor draws its two boxes and Reset on the page (the click itself is covered by the ui unit test:
        // the button can sit below the visible part of the scroll area)
        let tree = open_page(s, "Main window", "s-control-thumbnailsize-reset")?;
        let ids = test_ids_in(&tree);
        // Both size boxes must be on screen
        for id in ["s-control-thumbnailsize-width", "s-control-thumbnailsize-height"] {
            assert!(ids.iter().any(|i| i == id), "{id} in {ids:?}");
        }
        // 2. The setting command the editor sends is stored as an object in ApplicationConfig.json
        sx_e2e_client::harness::trigger_job(
            &mut s.client,
            "settings.set",
            json!({ "section": "application", "path": "ThumbnailSize", "value": { "Width": 200, "Height": 150 } }),
        )?;
        let folder = s.personal_folder.clone();
        sx_e2e_client::harness::wait_for(Duration::from_secs(15), "ThumbnailSize saved", || {
            let config = sx_e2e_client::harness::read_application_config(&folder)
                .ok()
                .flatten()?;
            (config["ThumbnailSize"] == json!({ "Width": 200, "Height": 150 })).then_some(())
        })?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SET-01][F-SET-14] a clipboard format is added with a variable and removed again
#[test]
fn a_clipboard_format_is_added_with_a_variable_and_removed() {
    run_test(&APP, &options(), "settings_window", "formats", |s| {
        open_page(s, "Clipboard formats", "s-format-add")?;
        when_idle(&mut s.client)?;
        // 1. Add opens the form; a variable button fills the format text; Save stores the row
        click(s, "s-format-add")?;
        wait_control(s, "s-format-save")?;
        // The form lays out over a few frames; a click before it settles can miss its button
        when_idle(&mut s.client)?;
        right_click(s, "s-format-text")?;
        wait_control(s, "s-variable-url")?;
        click(s, "s-variable-url")?;
        when_idle(&mut s.client)?;
        click(s, "s-format-save")?;
        let folder = s.personal_folder.clone();
        sx_e2e_client::harness::wait_for(Duration::from_secs(15), "the format saved", || {
            let config = sx_e2e_client::harness::read_application_config(&folder)
                .ok()
                .flatten()?;
            (config["ClipboardContentFormats"][0]["Format"] == json!("$url")).then_some(())
        })?;
        // 2. Select the row and remove it
        wait_control(s, "s-format-row-0")?;
        click(s, "s-format-row-0")?;
        when_idle(&mut s.client)?;
        click(s, "s-format-remove")?;
        sx_e2e_client::harness::wait_for(Duration::from_secs(15), "the format removed", || {
            let config = sx_e2e_client::harness::read_application_config(&folder)
                .ok()
                .flatten()?;
            config["ClipboardContentFormats"]
                .as_array()
                .is_some_and(Vec::is_empty)
                .then_some(())
        })?;
        when_idle(&mut s.client)?;
        Ok(())
    })
    .unwrap();
}

/// Presses the button `control` of the settings window and lets the frame settle.
fn press(s: &mut Session, control: &str) -> Result<(), String> {
    when_idle(&mut s.client)?;
    s.client
        .call("ui.clickId", json!({ "id": control, "viewport": "settings" }))?;
    Ok(())
}

/// Covers: [F-APP-19] Edit quick task menu… opens the quick task menu editor (`$TS` `quickTasks.openEditor`)
#[test]
fn the_edit_quick_task_menu_button_opens_the_quick_task_editor() {
    run_test(&APP, &options(), "settings_window", "quick-editor", |s| {
        // 1. The General page has the button
        open_page(s, "General", "s-control-editquicktaskmenu")?;
        // 2. Pressing it opens the editor window, which lists the default quick tasks
        press(s, "s-control-editquicktaskmenu")?;
        sx_e2e_client::harness::wait_for(Duration::from_secs(15), "the quick task editor", || {
            s.client
                .inspect("quick-task-editor")
                .ok()
                .filter(|tree| test_ids_in(tree).iter().any(|i| i == "s-qt-row-0"))
        })
        .map(|_| ())
    })
    .unwrap();
}

/// Covers: [F-APP-19] Image print settings… opens the print options window without an image (`$TS` `print.editSettings`)
#[test]
fn the_image_print_settings_button_opens_the_print_options_window() {
    run_test(&APP, &options(), "settings_window", "print-settings", |s| {
        // 1. The Print page has the button
        open_page(s, "Print", "s-control-printsettings")?;
        // 2. Pressing it opens the print options window
        press(s, "s-control-printsettings")?;
        sx_e2e_client::harness::wait_for(Duration::from_secs(15), "the print options window", || {
            s.client
                .inspect("print-options")
                .ok()
                .filter(|tree| !test_ids_in(tree).is_empty())
        })
        .map(|_| ())
    })
    .unwrap();
}
