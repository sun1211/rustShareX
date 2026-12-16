//! Port of `$TS` `apps/desktop/e2e/shell-quick-windows.test.ts` (S-SHELL-09..13, F-UI-15, F-UI-16, F-PIPE-01): the
//! actions toolbar, its editor, the drag-and-drop window, the quick task menu and its editor.
//!
//! The toolbar, its editor, the quick task menu (asked by the pipeline since plan B1) and the quick task editor
//! (R9-07) run on the live app. The editor's native close button cannot be pressed from the channel and the drop window
//! (S-SHELL-11) waits for R7-13: those cases have no test yet and are listed in `E2E-REPORT.md` with their `$TS` name
//! and the reason.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::editor::{check, click, fill, node, nodes_with};
use sx_e2e_client::harness::{read_application_config, trigger_job, wait_for};
use sx_e2e_client::pin::key_in;
use sx_e2e_client::pipeline::{
    close_pipeline_windows, configure_pipeline, saved_names, start_capture, wait_for_dialog,
};
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

static CAPTURE_APP: FileSession = OnceLock::new();

/// The app with the one-display fixture as its screen (the menu opens from a capture).
fn capture_options() -> SessionOptions {
    let fixture = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/display-layouts/single")
        .canonicalize()
        .expect("the fixture folder exists");
    SessionOptions {
        env: vec![(
            "SHAREX_E2E_FAKE_CAPTURE".to_owned(),
            fixture.to_string_lossy().into_owned(),
        )],
        ..options()
    }
}

/// The app with default settings.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// Runs a command; an open window keeps repainting until it is drawn, so the callers poll instead of settling.
fn command(s: &mut Session, id: &str, params: Value) -> Result<(), String> {
    trigger_job(&mut s.client, id, params).map(|_| ())
}

/// Sets one application setting through the settings command.
fn set(s: &mut Session, path: &str, value: Value) -> Result<(), String> {
    command(
        s,
        "settings.set",
        json!({ "section": "application", "path": path, "value": value }),
    )
}

/// Waits until the node `id` of `viewport` is drawn.
fn wait_node(s: &mut Session, viewport: &str, id: &str) -> Result<Value, String> {
    let found = wait_for(Duration::from_secs(20), id, || node(&mut s.client, viewport, id));
    // A miss reports the other drawn nodes to show what the window holds
    found.map_err(|e| {
        let ids: Vec<String> = nodes_with(&mut s.client, viewport, "s-")
            .iter()
            .filter_map(|n| n["id"].as_str().map(str::to_owned))
            .collect();
        let state = s
            .client
            .call("state.inspect", json!({}))
            .map(|v| {
                v["slices"]
                    .as_object()
                    .map(|m| {
                        m.iter()
                            .filter(|(k, _)| {
                                k.contains("oolbar") || k.contains("indow") || k.contains("hell")
                            })
                            .map(|(k, v)| format!("{k}={v}"))
                            .collect::<Vec<_>>()
                            .join(" | ")
                    })
                    .unwrap_or_default()
            })
            .unwrap_or_default();
        format!("{e}; ids {ids:?}; state {state}")
    })
}

/// How many nodes of `viewport` have an id starting with `prefix`.
fn count(s: &mut Session, viewport: &str, prefix: &str) -> usize {
    nodes_with(&mut s.client, viewport, prefix).len()
}

/// Whether the node is enabled.
fn enabled(s: &mut Session, viewport: &str, id: &str) -> bool {
    node(&mut s.client, viewport, id).is_some_and(|n| n["enabled"] == json!(true))
}

/// Waits until the saved application settings hold `expected` at `key`.
fn saved(s: &mut Session, key: &str, expected: &Value) -> Result<(), String> {
    let folder = s.personal_folder.clone();
    wait_for(Duration::from_secs(15), key, || {
        let config = read_application_config(&folder).ok()??;
        // Only the expected value ends the wait
        (config.get(key) == Some(expected)).then_some(())
    })
}

/// The label of a node, empty when it is not drawn.
fn label(s: &mut Session, viewport: &str, id: &str) -> String {
    node(&mut s.client, viewport, id)
        .and_then(|n| n["label"].as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// Opens the strip fresh: an earlier test may have left it open, and the toggle would close it.
fn open_strip(s: &mut Session) -> Result<(), String> {
    command(s, "actions_toolbar.close", json!({}))?;
    command(s, "actions_toolbar.toggle", json!({}))
}

/// Opens the strip and then the editor through the strip's own context menu.
fn open_editor(s: &mut Session) -> Result<(), String> {
    // 1. A short known list, 2. the strip, 3. the Edit… entry of the handle's context menu
    set(
        s,
        "ActionsToolbarList",
        json!(["RectangleRegion", "PrintScreen", "None"]),
    )?;
    open_strip(s)?;
    wait_node(s, "actions-toolbar", "s-at-handle")?;
    right_click(s, "actions-toolbar", "s-at-handle")?;
    wait_node(s, "actions-toolbar", "s-at-edit")?;
    click(&mut s.client, "actions-toolbar", "s-at-edit")?;
    wait_node(s, "actions-toolbar-editor", "s-te-list").map(|_| ())
}

/// A right click on the centre of a node.
fn right_click(s: &mut Session, viewport: &str, id: &str) -> Result<(), String> {
    let n = wait_node(s, viewport, id)?;
    let b = n["bounds"].as_array().cloned().unwrap_or_default();
    let at = |i: usize| b.get(i).and_then(Value::as_f64).unwrap_or(0.0);
    s.client
        .call(
            "ui.click",
            json!({ "x": (at(0) + at(2)) / 2.0, "y": (at(1) + at(3)) / 2.0, "button": "right", "viewport": viewport }),
        )
        .map(|_| ())
}

/// Covers: [S-SHELL-09][F-UI-15] a click on a button runs its job; the separator entry draws a divider
#[test]
fn c01_c02_a_click_on_a_button_runs_its_job_the_separator_entry_draws_a_divider() {
    run_test(&APP, &options(), "shell_quick_windows", "c01_c02", |s| {
        // 1. A strip with a tool job, a separator and another job
        set(s, "ActionsToolbarList", json!(["QRCode", "None", "HashCheck"]))?;
        open_strip(s)?;
        wait_node(s, "actions-toolbar", "s-at-job-QRCode")?;
        check(count(s, "actions-toolbar", "s-at-job-") == 2, || {
            "two job buttons".into()
        })?;
        check(count(s, "actions-toolbar", "s-at-separator-") == 1, || {
            "one separator".into()
        })?;
        // 2. Clicking a button opens the tool window like the hotkey job
        click(&mut s.client, "actions-toolbar", "s-at-job-QRCode")?;
        wait_for(Duration::from_secs(20), "qr-code window", || {
            s.client
                .inspect("qr-code")
                .ok()
                .filter(|t| t["nodes"].as_array().is_some_and(|n| !n.is_empty()))
        })?;
        // 3. The second button runs its own job
        click(&mut s.client, "actions-toolbar", "s-at-job-HashCheck")?;
        wait_for(Duration::from_secs(20), "hash-checker window", || {
            s.client
                .inspect("hash-checker")
                .ok()
                .filter(|t| t["nodes"].as_array().is_some_and(|n| !n.is_empty()))
        })
        .map(|_| ())
    })
    .unwrap();
}

/// Covers: [S-SHELL-09][F-UI-15] the context menu has the lock, stay-on-top, run-at-start-up, edit and close entries
#[test]
fn c03_the_context_menu_has_the_lock_stay_on_top_run_at_start_up_edit_and_close_entries() {
    run_test(&APP, &options(), "shell_quick_windows", "c03", |s| {
        // 1. Open the strip and its context menu on the handle
        open_strip(s)?;
        right_click(s, "actions-toolbar", "s-at-handle")?;
        wait_node(s, "actions-toolbar", "s-at-menu")?;
        // 2. Every entry of the design is present
        for id in [
            "s-at-lock",
            "s-at-topmost",
            "s-at-startup",
            "s-at-edit",
            "s-at-close",
        ] {
            check(node(&mut s.client, "actions-toolbar", id).is_some(), || {
                format!("entry {id}")
            })?;
        }
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SHELL-10][F-UI-15] lists one row per entry; Move up and Move down are enabled only where they can act
#[test]
fn o1_c01_lists_one_row_per_entry_move_up_and_move_down_are_enabled_only_where_they_can_act() {
    run_test(&APP, &options(), "shell_quick_windows", "o1_c01", |s| {
        open_editor(s)?;
        // 1. Three rows; nothing selected yet, so every row action is off
        wait_node(s, "actions-toolbar-editor", "s-te-row-2")?;
        check(count(s, "actions-toolbar-editor", "s-te-row-") == 3, || {
            "three rows".into()
        })?;
        // Remove, Up and Down all need a selected row
        for id in ["s-te-remove", "s-te-up", "s-te-down"] {
            check(!enabled(s, "actions-toolbar-editor", id), || {
                format!("{id} off without a selection")
            })?;
        }
        // 2. The first row cannot move up, the last cannot move down
        click(&mut s.client, "actions-toolbar-editor", "s-te-row-0")?;
        wait_for(Duration::from_secs(10), "down on", || {
            enabled(s, "actions-toolbar-editor", "s-te-down").then_some(())
        })?;
        check(!enabled(s, "actions-toolbar-editor", "s-te-up"), || {
            "first row cannot move up".into()
        })?;
        click(&mut s.client, "actions-toolbar-editor", "s-te-row-2")?;
        wait_for(Duration::from_secs(10), "up on", || {
            enabled(s, "actions-toolbar-editor", "s-te-up").then_some(())
        })?;
        check(!enabled(s, "actions-toolbar-editor", "s-te-down"), || {
            "last row cannot move down".into()
        })
    })
    .unwrap();
}

/// Covers: [S-SHELL-10][F-UI-15] Move down reorders and saves the list at once; the strip follows
#[test]
fn c02_move_down_reorders_and_saves_the_list_at_once_the_strip_follows() {
    run_test(&APP, &options(), "shell_quick_windows", "c02", |s| {
        open_editor(s)?;
        // 1. Move the first entry down by one
        wait_node(s, "actions-toolbar-editor", "s-te-row-0")?;
        click(&mut s.client, "actions-toolbar-editor", "s-te-row-0")?;
        wait_for(Duration::from_secs(10), "down on", || {
            enabled(s, "actions-toolbar-editor", "s-te-down").then_some(())
        })?;
        click(&mut s.client, "actions-toolbar-editor", "s-te-down")?;
        // 2. The saved list has the swapped order
        saved(
            s,
            "ActionsToolbarList",
            &json!(["PrintScreen", "RectangleRegion", "None"]),
        )?;
        // 3. The strip follows: its first button is the swapped one
        wait_for(Duration::from_secs(10), "strip order", || {
            let jobs = nodes_with(&mut s.client, "actions-toolbar", "s-at-job-");
            // The first button is the leftmost one: the accessibility tree does not list nodes in drawing order
            let first = jobs.iter().min_by(|a, b| {
                a["bounds"][0]
                    .as_f64()
                    .partial_cmp(&b["bounds"][0].as_f64())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })?;
            (first["id"] == json!("s-at-job-PrintScreen")).then_some(())
        })?;
        // 4. Moving back up restores the order (the moved row stays selected)
        click(&mut s.client, "actions-toolbar-editor", "s-te-up")?;
        saved(
            s,
            "ActionsToolbarList",
            &json!(["RectangleRegion", "PrintScreen", "None"]),
        )
    })
    .unwrap();
}

/// Covers: [S-SHELL-10][F-UI-15] Add offers every job in a menu and inserts the chosen one after the selection; Remove and Delete take rows out
#[test]
fn c03_c04_add_offers_every_job_in_a_menu_and_inserts_the_chosen_one_after_the_selection_remove_and_delete_take_rows_out()
 {
    run_test(&APP, &options(), "shell_quick_windows", "c03_c04", |s| {
        open_editor(s)?;
        let vp = "actions-toolbar-editor";
        // 1. Add with the second row selected puts the chosen job right after it
        wait_node(s, vp, "s-te-row-1")?;
        click(&mut s.client, vp, "s-te-row-1")?;
        click(&mut s.client, vp, "s-te-add")?;
        wait_node(s, vp, "s-te-menu")?;
        let choices = nodes_with(&mut s.client, vp, "s-te-choice-");
        // The first choice that is not the separator
        let job = choices
            .iter()
            .filter_map(|n| n["id"].as_str())
            .map(|id| id.trim_start_matches("s-te-choice-").to_owned())
            .find(|j| j != "None")
            .ok_or("no job in the add menu")?;
        click(&mut s.client, vp, &format!("s-te-choice-{job}"))?;
        saved(
            s,
            "ActionsToolbarList",
            &json!(["RectangleRegion", "PrintScreen", job, "None"]),
        )?;
        check(count(s, vp, "s-te-row-") == 4, || "four rows after Add".into())?;
        // 2. The new row is selected: Remove takes it out again
        click(&mut s.client, vp, "s-te-remove")?;
        saved(
            s,
            "ActionsToolbarList",
            &json!(["RectangleRegion", "PrintScreen", "None"]),
        )?;
        // 3. The Delete key removes the selected row too
        click(&mut s.client, vp, "s-te-row-0")?;
        key_in(&mut s.client, vp, "Delete", &[])?;
        saved(s, "ActionsToolbarList", &json!(["PrintScreen", "None"]))
    })
    .unwrap();
}

/// Covers: [S-SHELL-13][F-PIPE-01] lists the quick tasks; Reset asks first and Cancel keeps the list
#[test]
fn o1_c01_c06_lists_the_quick_tasks_reset_asks_first_and_cancel_keeps_the_list() {
    run_test(&APP, &options(), "shell_quick_windows", "qt_o1_c01_c06", |s| {
        let vp = "quick-task-editor";
        command(s, "quick_tasks.open_editor", json!({}))?;
        // 1. The default list is shown and no row is selected
        wait_node(s, vp, "s-qt-row-0")?;
        let rows = count(s, vp, "s-qt-row-");
        check(rows > 0, || "the default list has rows".into())?;
        // Edit, Remove, Up and Down all need a selected row
        for id in ["s-qt-edit", "s-qt-remove", "s-qt-up", "s-qt-down"] {
            check(!enabled(s, vp, id), || format!("{id} off without a selection"))?;
        }
        // 2. Reset asks for confirmation; Cancel changes nothing
        click(&mut s.client, vp, "s-qt-reset")?;
        wait_node(s, vp, "s-qt-confirm")?;
        click(&mut s.client, vp, "s-qt-confirm-cancel")?;
        wait_for(Duration::from_secs(10), "confirm gone", || {
            node(&mut s.client, vp, "s-qt-confirm").is_none().then_some(())
        })?;
        check(count(s, vp, "s-qt-row-") == rows, || "rows unchanged".into())
    })
    .unwrap();
}

/// Covers: [S-SHELL-13][F-PIPE-01] Add creates a named item, Move reorders, Remove deletes, Reset restores the defaults
#[test]
fn c02_c03_c04_c05_c06_add_creates_a_named_item_move_reorders_remove_deletes_reset_restores_the_defaults() {
    run_test(&APP, &options(), "shell_quick_windows", "qt_c02_c06", |s| {
        let vp = "quick-task-editor";
        command(s, "quick_tasks.open_editor", json!({}))?;
        wait_node(s, vp, "s-qt-row-0")?;
        let defaults = count(s, vp, "s-qt-row-");
        // 1. Add: the item dialog saves a named task with one after-capture action
        click(&mut s.client, vp, "s-qt-add")?;
        wait_node(s, vp, "s-qt-dialog")?;
        fill(&mut s.client, vp, "s-qt-name", "My quick save")?;
        let capture = nodes_with(&mut s.client, vp, "s-qt-capture-");
        let first = capture
            .iter()
            .filter_map(|n| n["id"].as_str())
            .find(|id| *id != "s-qt-capture-title")
            .ok_or("no capture action box")?
            .to_owned();
        click(&mut s.client, vp, &first)?;
        click(&mut s.client, vp, "s-qt-save")?;
        wait_for(Duration::from_secs(10), "dialog closed", || {
            node(&mut s.client, vp, "s-qt-dialog").is_none().then_some(())
        })?;
        wait_node(s, vp, &format!("s-qt-row-{defaults}"))?;
        check(
            label(s, vp, &format!("s-qt-row-{defaults}")).contains("My quick save"),
            || "the new row names the task".into(),
        )?;
        // 2. Move up puts the new item one row higher
        click(&mut s.client, vp, &format!("s-qt-row-{defaults}"))?;
        wait_for(Duration::from_secs(10), "up on", || {
            enabled(s, vp, "s-qt-up").then_some(())
        })?;
        click(&mut s.client, vp, "s-qt-up")?;
        wait_for(Duration::from_secs(10), "moved up", || {
            label(s, vp, &format!("s-qt-row-{}", defaults - 1))
                .contains("My quick save")
                .then_some(())
        })?;
        // 3. Edit renames it
        click(&mut s.client, vp, "s-qt-edit")?;
        wait_node(s, vp, "s-qt-dialog")?;
        fill(&mut s.client, vp, "s-qt-name", "Renamed task")?;
        click(&mut s.client, vp, "s-qt-save")?;
        wait_for(Duration::from_secs(10), "renamed", || {
            label(s, vp, &format!("s-qt-row-{}", defaults - 1))
                .contains("Renamed task")
                .then_some(())
        })?;
        // 4. Remove deletes it
        click(&mut s.client, vp, "s-qt-remove")?;
        wait_for(Duration::from_secs(10), "removed", || {
            (count(s, vp, "s-qt-row-") == defaults).then_some(())
        })?;
        // 5. Add again then cancel, then Reset restores the default list
        click(&mut s.client, vp, "s-qt-add")?;
        wait_node(s, vp, "s-qt-dialog")?;
        click(&mut s.client, vp, "s-qt-cancel")?;
        click(&mut s.client, vp, "s-qt-reset")?;
        wait_node(s, vp, "s-qt-confirm")?;
        click(&mut s.client, vp, "s-qt-confirm-reset")?;
        wait_for(Duration::from_secs(10), "reset", || {
            (count(s, vp, "s-qt-row-") == defaults).then_some(())
        })
    })
    .unwrap();
}

/// Covers: [S-SHELL-13][F-PIPE-01] the item dialog's Cancel adds nothing
#[test]
fn c07_the_item_dialog_s_cancel_adds_nothing() {
    run_test(&APP, &options(), "shell_quick_windows", "qt_c07", |s| {
        let vp = "quick-task-editor";
        command(s, "quick_tasks.open_editor", json!({}))?;
        wait_node(s, vp, "s-qt-row-0")?;
        let rows = count(s, vp, "s-qt-row-");
        // 1. Open the dialog, type a name and cancel
        click(&mut s.client, vp, "s-qt-add")?;
        wait_node(s, vp, "s-qt-dialog")?;
        fill(&mut s.client, vp, "s-qt-name", "Never saved")?;
        click(&mut s.client, vp, "s-qt-cancel")?;
        wait_for(Duration::from_secs(10), "dialog closed", || {
            node(&mut s.client, vp, "s-qt-dialog").is_none().then_some(())
        })?;
        // 2. The list is as before
        check(count(s, vp, "s-qt-row-") == rows, || "rows unchanged".into())
    })
    .unwrap();
}

/// Covers: [S-SHELL-12][F-PIPE-01] o1/c01/c02: lists the presets as buttons plus Continue and Cancel; Continue keeps the configured flags
#[test]
fn o1_c01_c02_lists_the_presets_as_buttons_plus_continue_and_cancel_continue_keeps_the_configured_flags() {
    run_test(
        &CAPTURE_APP,
        &capture_options(),
        "shell_quick_windows",
        "quick task menu",
        |s| {
            // 1. A capture with the menu flag and a save flag
            close_pipeline_windows(&mut s.client)?;
            configure_pipeline(
                &mut s.client,
                &s.personal_folder,
                &json!({ "namePattern": "qt-shot" }),
            )?;
            let before = saved_names(&s.personal_folder).len();
            start_capture(&mut s.client, "ShowQuickTaskMenu, SaveImageToFile")?;
            let tree = wait_for_dialog(&mut s.client, "quick-task-menu", "s-pipe-quick-continue")?;
            // The window root id (`s-shell-12`) is not published by any dialog window: not verified
            let ids = sx_e2e_client::screens::test_ids_in(&tree);
            // 2. At least one preset, then Continue and Cancel
            let presets = ids
                .iter()
                .filter(|i| i.starts_with("s-pipe-quick-preset-"))
                .count();
            check(presets > 0, || "no preset button".into())?;
            check(
                ids.iter().filter(|i| *i == "s-pipe-quick-cancel").count() == 1,
                || "no Cancel".into(),
            )?;
            // 3. Continue runs the flags of the settings: the file is saved
            click(&mut s.client, "quick-task-menu", "s-pipe-quick-continue")?;
            let folder = s.personal_folder.clone();
            wait_for(Duration::from_secs(15), "file saved by Continue", || {
                (saved_names(&folder).len() > before).then_some(())
            })
        },
    )
    .unwrap();
}
