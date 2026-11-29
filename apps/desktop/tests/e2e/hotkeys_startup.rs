//! Workflows at start-up (plan B-20, card R5-17; `$TS` `hotkeys-startup.test.ts`): the warning for hotkeys that could not
//! be registered, the repeat limit and the command-line forms `-workflow` and `-task`.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::wait_for;
use sx_e2e_client::hotkeys::{add_workflow, click, open_hotkeys, press, reset_to_defaults, wait_registered};
use sx_e2e_client::pipeline::press_accelerator;
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

/// The app launch of this file: a repeat limit of 1500 ms, as the `$TS` case seeds it.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        seed: vec![(
            "ApplicationConfig.json".into(),
            r#"{"HotkeyRepeatLimit":1500}"#.into(),
        )],
        ..SessionOptions::default()
    }
}

/// How many jobs the jobs feature dispatched since the app started.
fn dispatched(s: &mut Session) -> Result<u64, String> {
    let state = s.client.call("state.inspect", serde_json::json!({}))?;
    Ok(state["slices"]["sx_feature_jobs::state::JobsState"]["dispatched"]
        .as_u64()
        .unwrap_or(0))
}

/// Covers: [FS-03-03][F-HK-07] a second press inside HotkeyRepeatLimit is ignored; after the limit it runs again
#[test]
fn a_second_press_inside_the_repeat_limit_is_ignored() {
    run_test(&APP, &options(), "hotkeys_startup", "repeat_limit", |s| {
        open_hotkeys(s)?;
        reset_to_defaults(s)?;
        // Scenario: a workflow that opens the screenshots folder on Ctrl+Shift+O; a run is a dispatch of the jobs feature
        // (the capture of the `$TS` case needs the display fake: gap in the handoff, and the live limit patch of step 3)
        let row = add_workflow(s, "other", "OpenScreenshotsFolder")?;
        click(s, &format!("s-hotkeys-key-{row}"))?;
        press(s, "O", &["ctrl", "shift"])?;
        wait_registered(s, "Control+Shift+O")?;
        // 1. Two presses in a row: one run
        press_accelerator(&mut s.client, "Control+Shift+O")?;
        press_accelerator(&mut s.client, "Control+Shift+O")?;
        wait_for(Duration::from_secs(10), "first run", || {
            (dispatched(s).ok()? >= 1).then_some(())
        })?;
        assert_eq!(dispatched(s)?, 1);
        // 2. After the limit the same key works again
        std::thread::sleep(Duration::from_millis(1700));
        press_accelerator(&mut s.client, "Control+Shift+O")?;
        wait_for(Duration::from_secs(10), "second run", || {
            (dispatched(s).ok()? >= 2).then_some(())
        })?;
        assert_eq!(dispatched(s)?, 2);
        Ok(())
    })
    .unwrap();
}
