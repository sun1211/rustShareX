//! E2E of the auto capture window on the real app (plan B-38/B-41, card R8-10; screen S-CAP-05, F-AUTO-02).
//!
//! Original: `AutoCaptureForm`. Ported from: `$TS` `apps/desktop/e2e/cov-b-auto-capture.test.ts`. The screen is the
//! one-display fixture, so a shot that fires never reads the real screen.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{trigger_job, wait_for, when_idle};
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

/// The app with the one-display fixture as its screen.
fn options() -> SessionOptions {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/display-layouts/single")
        .canonicalize()
        .expect("the fixture folder exists");
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        env: vec![(
            "SHAREX_E2E_FAKE_CAPTURE".to_owned(),
            fixture.to_string_lossy().into_owned(),
        )],
        ..SessionOptions::default()
    }
}

/// The node of the window with this id, `None` until it is drawn.
fn node(s: &mut Session, id: &str) -> Option<serde_json::Value> {
    let tree = s.client.inspect("auto-capture").ok()?;
    tree["nodes"]
        .as_array()?
        .iter()
        .find(|n| n["id"].as_str() == Some(id))
        .cloned()
}

/// Whether a widget is drawn and enabled.
fn is_enabled(s: &mut Session, id: &str) -> Option<bool> {
    node(s, id).map(|n| n["enabled"].as_bool() == Some(true))
}

/// Covers: [S-CAP-05] [F-AUTO-02] the window shows Ready, locks its three options while a run is active and unlocks on Stop
#[test]
fn the_timing_options_lock_while_the_run_is_active_and_unlock_on_stop() {
    run_test(&APP, &options(), "auto_capture", "lock", |s| {
        when_idle(&mut s.client)?;
        // 1. The window opens from its job; the minimize option is off so a shot cannot hide the app
        trigger_job(
            &mut s.client,
            "auto_capture.configure",
            json!({ "minimizeToTray": false }),
        )?;
        trigger_job(&mut s.client, "jobs.run", json!({ "job": "AutoCapture" }))?;
        wait_for(Duration::from_secs(20), "the window", || {
            node(s, "auto-start-stop")
        })?;
        let status = node(s, "auto-status").and_then(|n| n["value"].as_str().map(str::to_owned));
        assert_eq!(status.as_deref(), Some("Ready"));
        // 2. All three options start enabled
        // Every option is enabled before a run
        for id in ["auto-repeat", "auto-minimize", "auto-wait"] {
            assert_eq!(is_enabled(s, id), Some(true), "{id} should start enabled");
        }
        // 3. Start locks them
        s.client.call(
            "ui.clickId",
            json!({ "id": "auto-start-stop", "viewport": "auto-capture" }),
        )?;
        wait_for(Duration::from_secs(10), "locked while running", || {
            (is_enabled(s, "auto-repeat") == Some(false)).then_some(())
        })?;
        // The other two follow the repeat box
        for id in ["auto-minimize", "auto-wait"] {
            assert_eq!(is_enabled(s, id), Some(false), "{id} should lock while running");
        }
        // 4. Stop unlocks them again
        s.client.call(
            "ui.clickId",
            json!({ "id": "auto-start-stop", "viewport": "auto-capture" }),
        )?;
        wait_for(Duration::from_secs(10), "unlocked after stop", || {
            (is_enabled(s, "auto-repeat") == Some(true)).then_some(())
        })?;
        // Likewise after Stop
        for id in ["auto-minimize", "auto-wait"] {
            assert_eq!(is_enabled(s, id), Some(true), "{id} should unlock after stop");
        }
        Ok(())
    })
    .unwrap();
}
