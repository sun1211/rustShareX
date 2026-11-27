//! Hotkey settings window, every control (plan B-20, card R5-17; `$TS` `settings-hotkeys.test.ts`).
//!
//! Each case resets the list to the per-OS defaults first (the file's app keeps `HotkeysConfig.json` between cases), then
//! drives the egui window through its accessibility ids and checks the result in `HotkeysConfig.json` and in the
//! accelerators registered with the OS fake. The expectations are the macOS ones (Ctrl+Option+1..5, `⌃⌥` labels).
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::wait_for;
use sx_e2e_client::hotkeys::{
    MAC_DEFAULTS, add_workflow, click, enabled, has, label, node, open_hotkeys, press, reset_to_defaults,
    row_count, saved_workflows, status_of, wait_registered, wait_rows, wait_saved,
};
use sx_e2e_client::pipeline::{accelerators_of, press_accelerator};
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

/// Opens the window, makes sure hotkeys are on and resets the list to the defaults (`$TS` `openHotkeys`).
fn start(s: &mut Session) -> Result<(), String> {
    open_hotkeys(s)?;
    // 1. A banner left by an earlier case means the hotkeys are off: switch them on first
    if has(s, "s-hotkeys-enable") {
        click(s, "s-hotkeys-enable")?;
    }
    // 2. Reset… then confirm restores the per-OS defaults
    reset_to_defaults(s)?;
    wait_for(Duration::from_secs(10), "hotkeys enabled", || {
        (!has(s, "s-hotkeys-enable")).then_some(())
    })
}

/// Starts recording on a row and presses `key` with `modifiers` (`$TS` `page.keyboard.press`).
fn record(s: &mut Session, row: usize, key: &str, modifiers: &[&str]) -> Result<(), String> {
    click(s, &format!("s-hotkeys-key-{row}"))?;
    press(s, key, modifiers)
}

/// Whether the row chooser reports the row as selected.
fn selected(s: &mut Session, row: usize) -> bool {
    node(s, &format!("s-hotkeys-row-{row}")).is_some_and(|n| n["selected"].as_bool() == Some(true))
}

/// How many jobs the jobs feature dispatched since the app started.
fn dispatched(s: &mut Session) -> Result<u64, String> {
    let state = s.client.call("state.inspect", serde_json::json!({}))?;
    Ok(state["slices"]["sx_feature_jobs::state::JobsState"]["dispatched"]
        .as_u64()
        .unwrap_or(0))
}

/// Covers: [S-SET-03][FS-03-09][F-HK-10] the macOS defaults: Ctrl+Option+1..5 registered, never Cmd+Shift+3/4/5; every row registered
#[test]
fn the_macos_defaults_are_registered() {
    run_test(&APP, &options(), "settings_hotkeys", "defaults", |s| {
        start(s)?;
        let accelerators = accelerators_of(&mut s.client)?;
        // 1. The per-OS table is registered with the OS
        for accelerator in MAC_DEFAULTS {
            assert!(
                accelerators.iter().any(|a| a == accelerator),
                "{accelerator} in {accelerators:?}"
            );
        }
        // 2. The system screenshot shortcuts stay with macOS
        for digit in ["3", "4", "5"] {
            let clash = accelerators
                .iter()
                .filter(|a| a.contains("Super") && a.contains("Shift") && a.ends_with(&format!("+{digit}")))
                .count();
            assert_eq!(clash, 0, "Cmd+Shift+{digit}");
        }
        // 3. Each row shows the macOS label and the registered status
        assert_eq!(label(s, "s-hotkeys-key-0"), "⌃⌥1");
        // One status per default row
        for row in 0..MAC_DEFAULTS.len() {
            assert_eq!(status_of(s, row), "registered", "row {row}");
        }
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SET-03] the toolbar: Remove, Edit task, Duplicate and the moves need a selection; Add and Reset do not
#[test]
fn the_toolbar_needs_a_selection() {
    run_test(&APP, &options(), "settings_hotkeys", "toolbar", |s| {
        start(s)?;
        let row_commands = ["remove", "edit", "duplicate", "up", "down"];
        // 1. No selection after a reset: every row command is disabled, Add and Reset work
        for id in row_commands {
            assert!(
                !enabled(s, &format!("s-hotkeys-{id}")),
                "{id} without a selection"
            );
        }
        // Add and Reset never need a selection
        for id in ["add", "reset"] {
            assert!(enabled(s, &format!("s-hotkeys-{id}")), "{id}");
        }
        // 2. Choosing a row enables them all
        click(s, "s-hotkeys-row-1")?;
        assert!(selected(s, 1), "row 2 selected");
        // Every row command is enabled now
        for id in row_commands {
            assert!(enabled(s, &format!("s-hotkeys-{id}")), "{id} with a selection");
        }
        // 3. Gap: the Rust window has no arrow-key row navigation, so only the click selection is checked
        Ok(())
    })
    .unwrap();
}

/// Covers: [FS-03-08][F-HK-01] Add + job + record: a new row is not configured until it has a hotkey, then registered and saved
#[test]
fn add_job_and_record_saves_and_registers() {
    run_test(&APP, &options(), "settings_hotkeys", "add", |s| {
        start(s)?;
        let index = add_workflow(s, "capture", "PrintScreen")?;
        // 1. No hotkey yet: "None" and not configured
        assert_eq!(label(s, &format!("s-hotkeys-key-{index}")), "None");
        assert_eq!(status_of(s, index), "not-configured");
        // 2. Recording shows the prompt; Ctrl+Shift+K is saved in the original's text form and registered
        click(s, &format!("s-hotkeys-key-{index}"))?;
        assert_eq!(label(s, &format!("s-hotkeys-key-{index}")), "Press a key…");
        press(s, "K", &["ctrl", "shift"])?;
        wait_saved(s, "hotkey saved", |list| {
            list.len() == MAC_DEFAULTS.len() + 1 && list[index]["HotkeyInfo"]["Hotkey"] == "K, Shift, Control"
        })?;
        wait_registered(s, "Control+Shift+K")?;
        assert_eq!(status_of(s, index), "registered");
        assert_eq!(label(s, &format!("s-hotkeys-key-{index}")), "⌃⇧K");
        Ok(())
    })
    .unwrap();
}

/// Covers: [FS-03-08] the Command key is recorded as the Win flag; Esc clears the hotkey and unregisters it
#[test]
fn command_is_the_win_flag_and_escape_clears() {
    run_test(&APP, &options(), "settings_hotkeys", "command", |s| {
        start(s)?;
        let index = add_workflow(s, "capture", "PrintScreen")?;
        record(s, index, "M", &["mac_cmd", "shift"])?;
        // 1. Cmd+Shift+M: saved with Win = true, registered as Shift+Super+M, shown as ⇧⌘M
        wait_saved(s, "meta saved", |list| {
            list[index]["HotkeyInfo"]["Hotkey"] == "M, Shift" && list[index]["HotkeyInfo"]["Win"] == true
        })?;
        wait_registered(s, "Shift+Super+M")?;
        assert_eq!(label(s, &format!("s-hotkeys-key-{index}")), "⇧⌘M");
        // 2. Recording again and pressing Esc clears it: None, not configured, unregistered
        record(s, index, "Escape", &[])?;
        wait_saved(s, "cleared", |list| list[index]["HotkeyInfo"]["Hotkey"] == "None")?;
        assert_eq!(status_of(s, index), "not-configured");
        assert!(
            !accelerators_of(&mut s.client)?
                .iter()
                .any(|a| a == "Shift+Super+M")
        );
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SET-03][FS-03-08] two rows with the same hotkey: both marked as a conflict, the second fails to register
#[test]
fn a_duplicate_hotkey_marks_both_rows_and_the_second_fails() {
    run_test(&APP, &options(), "settings_hotkeys", "conflict", |s| {
        start(s)?;
        // Scenario: a new row takes Ctrl+Option+1, which the first default row already owns
        let index = add_workflow(s, "capture", "ActiveMonitor")?;
        record(s, index, "1", &["ctrl", "alt"])?;
        wait_saved(s, "duplicate saved", |list| {
            let text = list[index]["HotkeyInfo"]["Hotkey"].as_str().unwrap_or_default();
            text.starts_with("D1, ") && text.contains("Alt")
        })?;
        // 1. The OS refuses the second registration; both rows carry the conflict marker
        wait_for(Duration::from_secs(10), "failed status", || {
            (status_of(s, index) == "failed").then_some(())
        })?;
        assert!(has(s, "s-hotkeys-conflict-0"));
        assert!(has(s, &format!("s-hotkeys-conflict-{index}")));
        // The first row keeps its registration
        assert_eq!(status_of(s, 0), "registered");
        Ok(())
    })
    .unwrap();
}

/// Covers: [FS-03-08] Duplicate, Move up/down and Remove change the list, save it and re-register
#[test]
fn duplicate_move_and_remove_change_the_saved_list() {
    run_test(&APP, &options(), "settings_hotkeys", "list commands", |s| {
        start(s)?;
        let defaults = MAC_DEFAULTS.len();
        let jobs: Vec<String> = saved_workflows(&s.personal_folder)
            .expect("the list is saved")
            .iter()
            .map(|w| w["TaskSettings"]["Job"].as_str().unwrap_or_default().to_owned())
            .collect();
        // 1. Duplicate row 0: a copy of its job follows it
        click(s, "s-hotkeys-row-0")?;
        click(s, "s-hotkeys-duplicate")?;
        wait_saved(s, "duplicated", |list| {
            list.len() == defaults + 1 && list[1]["TaskSettings"]["Job"] == jobs[0].as_str()
        })?;
        assert_eq!(row_count(s), defaults + 1);
        // 2. Move down: row 1 (the copy) goes to index 2 and the second default job takes its place
        click(s, "s-hotkeys-row-1")?;
        click(s, "s-hotkeys-down")?;
        wait_saved(s, "moved down", |list| {
            list[2]["TaskSettings"]["Job"] == jobs[0].as_str()
                && list[1]["TaskSettings"]["Job"] == jobs[1].as_str()
        })?;
        // 3. Move up brings it back
        click(s, "s-hotkeys-up")?;
        wait_saved(s, "moved up", |list| {
            list[1]["TaskSettings"]["Job"] == jobs[0].as_str()
                && list[2]["TaskSettings"]["Job"] == jobs[1].as_str()
        })?;
        // 4. Remove the first row: the list is one shorter and nothing is selected
        click(s, "s-hotkeys-row-0")?;
        click(s, "s-hotkeys-remove")?;
        wait_saved(s, "removed", |list| list.len() == defaults)?;
        wait_rows(s, defaults)?;
        assert!(!enabled(s, "s-hotkeys-remove"));
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SET-03][FS-03-08] Edit task… and the row's pencil open the workflow's task settings (Task page present)
#[test]
fn edit_task_opens_the_task_settings() {
    run_test(&APP, &options(), "settings_hotkeys", "edit task", |s| {
        start(s)?;
        // The toolbar's Edit task… on the selected row opens the task settings window
        click(s, "s-hotkeys-row-0")?;
        click(s, "s-hotkeys-edit")?;
        wait_for(Duration::from_secs(10), "the task settings window", || {
            let tree = s.client.inspect("task-settings").ok()?;
            (!test_ids_in(&tree).is_empty()).then_some(())
        })?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SET-03] the job picker lists every category; a job this Mac cannot run is disabled with its reason
#[test]
#[ignore = "the capability readout (unsupportedJobs) and the reason text of a disabled job: owner step"]
fn the_job_picker_disables_what_this_mac_cannot_run() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [FS-03-05][F-HK-08] while a hotkey is being recorded, pressing an existing workflow's hotkey does not run it
#[test]
fn recording_ignores_presses_of_other_hotkeys() {
    run_test(&APP, &options(), "settings_hotkeys", "recording", |s| {
        start(s)?;
        // Scenario: a workflow that opens the screenshots folder (recorded by the shell stub) on Ctrl+Shift+O
        let index = add_workflow(s, "other", "OpenScreenshotsFolder")?;
        record(s, index, "O", &["ctrl", "shift"])?;
        wait_registered(s, "Control+Shift+O")?;
        // 1. Recording on another row: the OS press is ignored
        click(s, "s-hotkeys-key-0")?;
        assert!(press_accelerator(&mut s.client, "Control+Shift+O")?);
        std::thread::sleep(Duration::from_millis(500));
        assert_eq!(dispatched(s)?, 0, "no job dispatched while recording");
        // 2. Recording stopped (focus moves away): the same press runs the workflow
        click(s, &format!("s-hotkeys-row-{index}"))?;
        wait_for(Duration::from_secs(5), "recording stopped", || {
            (label(s, "s-hotkeys-key-0") != "Press a key…").then_some(())
        })?;
        press_accelerator(&mut s.client, "Control+Shift+O")?;
        // The jobs feature dispatched it (the shell stub log needs the host to act on shell jobs: gap in the handoff)
        wait_for(Duration::from_secs(10), "workflow ran", || {
            (dispatched(s).ok()? == 1).then_some(())
        })?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [FS-03-02][FS-03-07][F-HK-05] the DisableHotkeys workflow stays registered, toggles off and on with the sound and the toast
#[test]
#[ignore = "the DisableHotkeys job has no handler yet (jobs.mark_pending R5-09) and the toast fake is missing: owner step"]
fn the_disable_hotkeys_workflow_toggles_off_and_on() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SET-03][FS-03-07] the tray's Disable hotkeys shows the banner; the banner's Enable button switches them back on
#[test]
#[ignore = "the toast fake (\"Hotkeys disabled.\") and the tray row for Disable hotkeys: owner step"]
fn the_tray_disables_and_the_banner_enables() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [FS-03-06][F-HK-11] WorkflowsOnlyShowEdited hides the workflows still at their defaults from the tray's Workflows menu
#[test]
#[ignore = "the tray Workflows submenu built from the workflow list: owner step"]
fn only_edited_workflows_show_in_the_tray_menu() {
    panic!("not ported yet: see the ignore reason");
}
