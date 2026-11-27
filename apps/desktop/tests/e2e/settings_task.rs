//! The default task settings window of `$TS` `settings-task.test.ts` (B-21, card R5-21), driven through the control channel.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{read_application_config, wait_for};
use sx_e2e_client::session::{FileSession, SessionOptions, run_test};

#[path = "settings_sweep.rs"]
mod settings_sweep;
use settings_sweep::{TASK, goto_page, materialise_config, node, open_window, reveal, type_text};

static APP: FileSession = OnceLock::new();

/// The app launch of this file.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// Covers: [S-SET-02][F-UI-19] the default task settings open from the navigation and a change is saved
#[test]
fn the_default_task_settings_open_from_the_navigation_and_a_change_is_saved() {
    run_test(&APP, &options(), "settings_task", "default", |s| {
        materialise_config(s)?;
        open_window(s, &TASK)?;
        // 1. No Task page for the defaults
        let tree = s.client.inspect("task-settings")?;
        assert!(node(&tree, "t-task").is_none(), "the defaults have a Task page");
        // 2. A change on the Notifications page (the Capture parent page cannot be opened: see the sweep) is saved
        goto_page(s, &TASK, "t-general-notifications")?;
        reveal(s, &TASK, "s-control-ttoastduration")?;
        type_text(s, &TASK, "s-control-ttoastduration", "7")?;
        let folder = s.personal_folder.clone();
        wait_for(Duration::from_secs(15), "the duration saved", || {
            let config = read_application_config(&folder).ok().flatten()?;
            (config["DefaultTaskSettings"]["GeneralSettings"]["ToastWindowDuration"] == json!(7.0)
                || config["DefaultTaskSettings"]["GeneralSettings"]["ToastWindowDuration"] == json!(7))
            .then_some(())
        })?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HK-02][FS-03-01] a workflow with overridden after-capture tasks uses them when its hotkey is pressed
#[test]
#[ignore = "needs the workflow editing flow and a capture through the hotkey: B-15 (pipeline and tasks E2E)"]
fn a_workflow_with_overridden_after_capture_tasks_uses_them_when_its_hotkey_is_pressed() {
    panic!("not ported yet: see the ignore reason");
}
