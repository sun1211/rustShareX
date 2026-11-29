//! E2E: the history window and the image history window open on request and draw their search box and empty state.
//! Ported from `$TS apps/desktop/e2e/history.test.ts` (open cases).

use serde_json::json;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{trigger_job, wait_for, when_idle};
use sx_e2e_client::session::{FileSession, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

/// The app with no seeded history.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// Opens the window through the history command and waits for the node `id` of `viewport`.
fn open_and_find(
    s: &mut sx_e2e_client::session::Session,
    image: bool,
    viewport: &str,
    id: &str,
) -> Result<(), String> {
    // Ask for the window, then wait until the node is drawn
    when_idle(&mut s.client)?;
    trigger_job(
        &mut s.client,
        "history.open_window",
        json!({ "image": image, "open": true }),
    )?;
    wait_for(Duration::from_secs(20), id, || {
        let tree = s.client.inspect(viewport).ok()?;
        tree["nodes"]
            .as_array()?
            .iter()
            .find(|n| n["id"].as_str() == Some(id))
            .map(|_| ())
    })
}

/// Covers: [F-HIST-01] the history window opens with its search box
#[test]
fn the_history_window_opens_with_its_search_box() {
    run_test(&APP, &options(), "history_windows", "history", |s| {
        open_and_find(s, false, "history", "s-hist-search")
    })
    .unwrap();
}

/// Covers: [F-HIST-02] the image history window opens with its search box
#[test]
fn the_image_history_window_opens_with_its_search_box() {
    run_test(&APP, &options(), "history_windows", "image_history", |s| {
        open_and_find(s, true, "image-history", "s-hist-search")
    })
    .unwrap();
}

/// Covers: [F-HIST-01] the OpenHistory job opens the history window
#[test]
fn the_open_history_job_opens_the_window() {
    run_test(&APP, &options(), "history_windows", "job_history", |s| {
        when_idle(&mut s.client)?;
        // The job, not the window command, is what the tray and the hotkeys run
        trigger_job(&mut s.client, "jobs.run", json!({ "job": "OpenHistory" }))?;
        wait_for(Duration::from_secs(20), "s-hist-search", || {
            let tree = s.client.inspect("history").ok()?;
            tree["nodes"]
                .as_array()?
                .iter()
                .find(|n| n["id"].as_str() == Some("s-hist-search"))
                .map(|_| ())
        })
    })
    .unwrap();
}

/// Covers: [F-HIST-02] the OpenImageHistory job opens the image history window
#[test]
fn the_open_image_history_job_opens_the_window() {
    run_test(&APP, &options(), "history_windows", "job_image_history", |s| {
        when_idle(&mut s.client)?;
        // The job, not the window command, is what the tray and the hotkeys run
        trigger_job(&mut s.client, "jobs.run", json!({ "job": "OpenImageHistory" }))?;
        wait_for(Duration::from_secs(20), "s-hist-search", || {
            let tree = s.client.inspect("image-history").ok()?;
            tree["nodes"]
                .as_array()?
                .iter()
                .find(|n| n["id"].as_str() == Some("s-hist-search"))
                .map(|_| ())
        })
    })
    .unwrap();
}
