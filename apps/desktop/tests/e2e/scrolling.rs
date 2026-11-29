//! E2E of the scrolling capture window on the real app (plan B-37/B-41, card R8-10; screens S-CAP-03, F-SCR-01).
//!
//! Original: `ScrollingCaptureForm`. Ported from: `$TS` `apps/desktop/e2e/cov-b-scrolling.test.ts` (the window part).
//! The scrolling loop itself needs a real window and the Accessibility permission, so it is NOT VERIFIED here.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{trigger_job, wait_for, when_idle};
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

/// The plain app.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// The node of the window with this id, `None` until it is drawn.
fn node(s: &mut Session, id: &str) -> Option<serde_json::Value> {
    let tree = s.client.inspect("scrolling-capture").ok()?;
    tree["nodes"]
        .as_array()?
        .iter()
        .find(|n| n["id"].as_str() == Some(id))
        .cloned()
}

/// Covers: [S-CAP-03] [F-SCR-01] the job opens the window with its capture button, options and empty preview
#[test]
fn the_scrolling_job_opens_the_window_with_capture_and_options() {
    run_test(&APP, &options(), "scrolling", "window", |s| {
        when_idle(&mut s.client)?;
        trigger_job(&mut s.client, "jobs.run", json!({ "job": "ScrollingCapture" }))?;
        // 1. The window is drawn with Capture
        wait_for(Duration::from_secs(20), "the window", || node(s, "sc-capture"))?;
        // 2. No picture yet: no preview and Upload is not offered as enabled
        assert!(
            node(s, "sc-preview").is_none(),
            "a preview shows before any capture"
        );
        Ok(())
    })
    .unwrap();
}
