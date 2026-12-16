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
        // 2. A change on the Notifications page is saved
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

/// Covers: [UI-F-7-01][S-SET-02] a click on the Tools group row opens the group's own page (the Screen color picker card), not its first child
#[test]
fn ui_f_7_01_a_group_row_opens_the_group_page_in_the_real_window() {
    run_test(&APP, &options(), "settings_task", "group page", |s| {
        open_window(s, &TASK)?;
        // 1. Tools is a group row near the bottom of the list
        goto_page(s, &TASK, "t-tools")?;
        // 2. The page shows the colour picker's Format field, which only the group page has
        wait_for(
            Duration::from_secs(15),
            "the Format field of the Screen color picker",
            || {
                let tree = s.client.inspect("task-settings").ok()?;
                node(&tree, "s-control-tcolorformat").map(|_| ())
            },
        )?;
        // 3. And not the Image editor page it used to open
        let tree = s.client.inspect("task-settings")?;
        assert!(
            node(&tree, "s-control-tquickcrop").is_none(),
            "the first child page is shown"
        );
        Ok(())
    })
    .unwrap();
}
