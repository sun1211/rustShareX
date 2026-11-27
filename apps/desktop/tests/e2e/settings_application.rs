//! The application settings window of `$TS` `settings-application.test.ts` (B-21, card R5-21), driven through the
//! control channel from the main window's navigation.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{read_application_config, wait_for};
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};

#[path = "settings_sweep.rs"]
mod settings_sweep;
use settings_sweep::{APPLICATION, goto_page, materialise_config, node, open_window, reveal, type_text};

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

/// Opens the select and picks its n-th option.
fn pick(s: &mut Session, id: &str, option: usize) -> Result<(), String> {
    click(s, id)?;
    click(s, &format!("{id}-opt-{option}"))
}

/// The saved value of a top level key.
fn saved(s: &Session, key: &str) -> Option<Value> {
    read_application_config(&s.personal_folder)
        .ok()
        .flatten()?
        .get(key)
        .cloned()
}

/// Covers: [S-SET-01][F-UI-18] opens from the navigation with the design's pages and General selected
#[test]
fn opens_from_the_navigation_with_the_design_s_pages_and_general_selected() {
    run_test(&APP, &options(), "settings_application", "opens", |s| {
        open_window(s, &APPLICATION)?;
        let tree = s.client.inspect("settings")?;
        // 1. Every page of the design has its navigation row (the rows below the fold are in the tree too)
        for page in [
            "general",
            "theme",
            "integration",
            "paths",
            "settings",
            "main-window",
            "clipboard-formats",
            "upload",
            "history",
            "print",
            "proxy",
            "advanced",
            "checklist",
        ] {
            assert!(node(&tree, page).is_some(), "no navigation row `{page}`");
        }
        // 2. The General page is the one shown
        assert!(
            node(&tree, "s-control-showtray").is_some(),
            "the General page is not shown"
        );
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SET-01][F-UI-18] a checkbox, a number and a combo are saved to ApplicationConfig.json
#[test]
fn a_checkbox_a_number_and_a_combo_are_saved_to_application_config_json() {
    run_test(&APP, &options(), "settings_application", "saved", |s| {
        materialise_config(s)?;
        open_window(s, &APPLICATION)?;
        // 1. General: Remember main window position flips
        let before = saved(s, "RememberMainFormPosition").ok_or("no stored flag")?;
        click(s, "s-control-remembermainformposition")?;
        wait_for(Duration::from_secs(15), "the flag saved", || {
            (saved(s, "RememberMainFormPosition")? != before).then_some(())
        })?;
        // 2. Upload: the simultaneous upload limit typed above the maximum is clamped to 25
        goto_page(s, &APPLICATION, "upload")?;
        reveal(s, &APPLICATION, "s-control-uploadlimit")?;
        type_text(s, &APPLICATION, "s-control-uploadlimit", "99")?;
        wait_for(Duration::from_secs(15), "the limit saved", || {
            (saved(s, "UploadLimit")? == json!(25)).then_some(())
        })?;
        // 3. Upload: the buffer size combo stores another power of two
        let power = saved(s, "BufferSizePower").ok_or("no stored buffer size")?;
        reveal(s, &APPLICATION, "s-control-buffersizepower")?;
        // Pick an option different from the stored one
        let option = if power == json!(0) { 1 } else { 0 };
        pick(s, "s-control-buffersizepower", option)?;
        wait_for(Duration::from_secs(15), "the buffer size saved", || {
            (saved(s, "BufferSizePower")? != power).then_some(())
        })?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SET-01][F-UI-18] language needs a restart: the banner appears
#[test]
fn language_needs_a_restart_the_banner_appears() {
    run_test(&APP, &options(), "settings_application", "restart", |s| {
        open_window(s, &APPLICATION)?;
        goto_page(s, &APPLICATION, "general")?;
        // 1. No banner before a restart control changes
        let tree = s.client.inspect("settings")?;
        assert!(
            node(&tree, "s-restart-now").is_none(),
            "the banner is shown at the start"
        );
        // 2. Another language shows the banner
        pick(s, "s-control-language", 1)?;
        wait_for(Duration::from_secs(10), "the restart banner", || {
            let tree = s.client.inspect("settings").ok()?;
            node(&tree, "s-restart-now").map(|_| ())
        })?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SET-01][F-UI-18] search finds the proxy page's controls
#[test]
#[ignore = "the navigation search filters page titles only, there is no control search result view: B-16 follow-up (R5-13 application settings window)"]
fn search_finds_the_proxy_page_s_controls() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SET-01][F-UI-18] a clipboard format is added through the overlay and saved
#[test]
fn a_clipboard_format_is_added_through_the_overlay_and_saved() {
    run_test(&APP, &options(), "settings_application", "format", |s| {
        open_window(s, &APPLICATION)?;
        goto_page(s, &APPLICATION, "clipboard-formats")?;
        // 1. Add… opens the overlay; a variable button fills the format text; Save stores the row
        click(s, "s-format-add")?;
        click(s, "s-variable-url")?;
        click(s, "s-format-save")?;
        wait_for(Duration::from_secs(15), "the format saved", || {
            let formats = saved(s, "ClipboardContentFormats")?;
            (formats[0]["Format"] == json!("$url")).then_some(())
        })?;
        Ok(())
    })
    .unwrap();
}
