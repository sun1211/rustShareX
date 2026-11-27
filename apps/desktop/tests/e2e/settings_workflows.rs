//! Hotkey settings, the workflow list edited in the window (plan B-20, card R5-17; `$TS` `settings-workflows.test.ts`):
//! saved to `HotkeysConfig.json` and re-registered with the OS.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::sync::OnceLock;
use sx_e2e_client::hotkeys::{
    add_workflow, click, enabled, label, open_hotkeys, press, reset_to_defaults, row_count, status_of,
    wait_registered, wait_rows, wait_saved,
};
use sx_e2e_client::pipeline::accelerators_of;
use sx_e2e_client::session::{FileSession, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

/// The app launch of this file.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// Covers: [S-SET-03][F-HK-09] lists the default workflows with their statuses and the toolbar state
#[test]
fn lists_the_default_workflows_with_statuses_and_the_toolbar_state() {
    run_test(&APP, &options(), "settings_workflows", "list", |s| {
        open_hotkeys(s)?;
        reset_to_defaults(s)?;
        // 1. One row per default workflow, each with a status
        let rows = row_count(s);
        assert!(rows > 3, "{rows} rows");
        // Each row has a status
        for row in 0..rows {
            assert!(!status_of(s, row).is_empty(), "status of row {row}");
        }
        // 2. Nothing selected: Remove / Edit / Duplicate / moves are disabled
        for id in ["remove", "edit", "duplicate", "up", "down"] {
            assert!(!enabled(s, &format!("s-hotkeys-{id}")), "{id}");
        }
        // 3. The default hotkeys are registered with the OS
        assert!(!accelerators_of(&mut s.client)?.is_empty());
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SET-03][F-HK-09] add a workflow, pick its job and record a hotkey: saved and registered
#[test]
fn add_a_workflow_pick_its_job_and_record_a_hotkey() {
    run_test(&APP, &options(), "settings_workflows", "add_record", |s| {
        open_hotkeys(s)?;
        reset_to_defaults(s)?;
        // 1. Add + pick the job through the categorised menu: the new row is the last one
        let row = add_workflow(s, "capture", "PrintScreen")?;
        // 2. Record Ctrl+Shift+K on the hotkey button
        click(s, &format!("s-hotkeys-key-{row}"))?;
        assert_eq!(label(s, &format!("s-hotkeys-key-{row}")), "Press a key…");
        press(s, "K", &["ctrl", "shift"])?;
        wait_saved(s, "hotkey saved", |list| {
            list[row]["HotkeyInfo"]["Hotkey"] == "K, Shift, Control"
        })?;
        // 3. The OS registration follows the change
        wait_registered(s, "Control+Shift+K")?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SET-03][F-HK-09] Reset asks for confirmation and restores the default list
#[test]
fn reset_asks_for_confirmation_and_restores_the_default_list() {
    run_test(&APP, &options(), "settings_workflows", "reset", |s| {
        open_hotkeys(s)?;
        reset_to_defaults(s)?;
        let defaults = row_count(s);
        // 1. Add a row, then Reset… and its confirmation bring the default count back
        click(s, "s-hotkeys-add")?;
        wait_rows(s, defaults + 1)?;
        click(s, "s-hotkeys-reset")?;
        click(s, "s-hotkeys-reset-confirm")?;
        wait_rows(s, defaults)
    })
    .unwrap();
}
