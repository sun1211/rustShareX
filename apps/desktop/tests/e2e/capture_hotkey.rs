//! E2E of the capture hotkey on the real app (plan B-13, card R5-18; flow FS-05-01): a registered global hotkey is pressed
//! on the OS fake, the screen of the fixture is captured, the file is saved and the capture lands in the history.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{screenshot_files, wait_for, when_idle};
use sx_e2e_client::pipeline::{accelerators_of, press_accelerator};
use sx_e2e_client::session::{FileSession, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

/// The app with the one-display fixture as its screen.
fn options() -> SessionOptions {
    let layout = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/display-layouts/single")
        .canonicalize()
        .expect("the fixture folder exists");
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        env: vec![(
            "SHAREX_E2E_FAKE_CAPTURE".to_owned(),
            layout.to_string_lossy().into_owned(),
        )],
        ..SessionOptions::default()
    }
}

/// Covers: [F-CAP-06][F-HK-01][FS-05-01] the fullscreen hotkey captures the screen, saves the file and records it in the history
#[test]
fn the_fullscreen_hotkey_saves_a_file_and_lands_in_the_history() {
    run_test(&APP, &options(), "capture_hotkey", "hotkey", |s| {
        when_idle(&mut s.client)?;
        // 1. The hotkey of the fullscreen job is registered with the OS (the wait itself is the check)
        wait_for(Duration::from_secs(15), "registered hotkeys", || {
            accelerators_of(&mut s.client).ok().filter(|a| !a.is_empty())
        })?;
        // 2. Nothing is saved before the press
        assert!(screenshot_files(&s.personal_folder).is_empty());
        // 3. Pressing the default key of the fullscreen job (flow 03, section 5) runs it; the OS fake reports it matched
        let fullscreen = if cfg!(target_os = "macos") {
            "Control+Alt+2"
        } else {
            "PrintScreen"
        };
        assert!(press_accelerator(&mut s.client, fullscreen)?);
        when_idle(&mut s.client)?;
        // 4. The capture is saved as a file (the wait itself is the check)
        let personal = s.personal_folder.clone();
        wait_for(Duration::from_secs(15), "the captured file", || {
            Some(screenshot_files(&personal)).filter(|f| !f.is_empty())
        })?;
        // 5. The history counted one added row once the record landed
        wait_for(Duration::from_secs(15), "the history entry", || {
            let state = s.client.call("state.inspect", json!({})).ok()?;
            let slice = &state["slices"]["sx_feature_history::state::HistoryState"];
            (slice["added"].as_u64().unwrap_or(0) >= 1).then_some(())
        })?;
        Ok(())
    })
    .unwrap();
}
