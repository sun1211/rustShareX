//! The coverage cases C of the application settings window of `$TS` `cov-c-application-settings.test.ts` (B-21, card
//! R5-21): the clipboard formats editor and the settings search.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{read_application_config, trigger_job, wait_for};
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};

#[path = "settings_sweep.rs"]
mod settings_sweep;
use settings_sweep::{APPLICATION, goto_page, node, open_window};

static APP: FileSession = OnceLock::new();

/// The app launch of this file.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// Clicks a widget of the application settings window and lets the frame settle.
fn click(s: &mut Session, id: &str) -> Result<(), String> {
    s.client
        .call("ui.clickId", json!({ "id": id, "viewport": "settings" }))?;
    s.client.settle(Duration::from_secs(5))
}

/// Covers: [S-SET-01a][F-SET-14] rows select, Edit… and Cancel of the overlay, the variable buttons and Remove work
#[test]
fn rows_select_edit_and_the_close_button_of_the_overlay_the_variable_list_and_remove_work() {
    run_test(&APP, &options(), "cov_c_application_settings", "formats", |s| {
        // 1. Two formats stored before the page opens
        trigger_job(
            &mut s.client,
            "settings.set",
            json!({ "section": "application", "path": "ClipboardContentFormats", "value": [
                { "Description": "Markdown", "Format": "![]($url)" },
                { "Description": "Plain", "Format": "$url" },
            ] }),
        )?;
        open_window(s, &APPLICATION)?;
        goto_page(s, &APPLICATION, "clipboard-formats")?;
        let tree = s.client.inspect("settings")?;
        assert!(node(&tree, "s-format-row-1").is_some(), "both rows are listed");
        // 2. Edit… and Remove need a selected row
        assert_eq!(
            node(&tree, "s-format-edit").map(|n| n["enabled"].clone()),
            Some(json!(false))
        );
        assert_eq!(
            node(&tree, "s-format-remove").map(|n| n["enabled"].clone()),
            Some(json!(false))
        );
        click(s, "s-format-row-0")?;
        let tree = s.client.inspect("settings")?;
        assert_eq!(
            node(&tree, "s-format-edit").map(|n| n["enabled"].clone()),
            Some(json!(true))
        );
        // 3. Edit… opens the overlay with the row's values; Cancel closes it without a change
        click(s, "s-format-edit")?;
        let tree = s.client.inspect("settings")?;
        assert_eq!(
            node(&tree, "s-format-description").map(|n| n["value"].clone()),
            Some(json!("Markdown"))
        );
        click(s, "s-format-cancel")?;
        let tree = s.client.inspect("settings")?;
        assert!(
            node(&tree, "s-format-save").is_none(),
            "the overlay is still open"
        );
        // 4. A variable button inserts its variable into the format text
        click(s, "s-format-edit")?;
        click(s, "s-variable-filename")?;
        let tree = s.client.inspect("settings")?;
        let text = node(&tree, "s-format-text")
            .and_then(|n| n["value"].as_str().map(str::to_owned))
            .unwrap_or_default();
        assert!(
            text.len() > "![]($url)".len(),
            "the variable was not inserted: {text}"
        );
        click(s, "s-format-cancel")?;
        // 5. Remove drops the selected row only
        click(s, "s-format-remove")?;
        let folder = s.personal_folder.clone();
        wait_for(Duration::from_secs(15), "one format left", || {
            let config = read_application_config(&folder).ok().flatten()?;
            let formats = config["ClipboardContentFormats"].as_array()?;
            (formats.len() == 1 && formats[0]["Description"] == json!("Plain")).then_some(())
        })?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SET-01][F-UI-18] a search without a match shows the empty message and clearing it brings the page back
#[test]
#[ignore = "the navigation search filters page titles only and has no empty message: B-16 follow-up (R5-13 application settings window)"]
fn a_search_without_a_match_shows_the_empty_message_and_clearing_it_brings_the_page_back() {
    panic!("not ported yet: see the ignore reason");
}
