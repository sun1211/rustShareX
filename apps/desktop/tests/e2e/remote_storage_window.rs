//! E2E: the remote storage browser opens on request and, with no account configured, says so instead of listing.
//! Ported from `$TS apps/desktop/e2e/remote-storage.test.ts` (open case); listing against a server is covered by the
//! `remote_host` integration tests, because the e2e app has no FTP account to browse.

use serde_json::json;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{trigger_job, wait_for, when_idle};
use sx_e2e_client::session::{FileSession, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

/// The app with default settings: no FTP or S3 account.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// Waits until the node `id` is drawn in the browser window.
fn find(s: &mut sx_e2e_client::session::Session, id: &str) -> Result<(), String> {
    // Poll the window's tree until the node shows up
    wait_for(Duration::from_secs(20), id, || {
        let tree = s.client.inspect("remote-storage").ok()?;
        tree["nodes"]
            .as_array()?
            .iter()
            .find(|n| n["id"].as_str() == Some(id))
            .map(|_| ())
    })
}

/// Covers: [F-T-31] the browser opens with its toolbar and, without an account, the empty text
#[test]
fn the_browser_opens_and_says_that_no_account_is_configured() {
    run_test(&APP, &options(), "remote_storage_window", "open", |s| {
        when_idle(&mut s.client)?;
        // The window command is what the Tools menu entry runs
        trigger_job(
            &mut s.client,
            "remote_storage.open_window",
            json!({ "open": true }),
        )?;
        find(s, "s-rs-upload")?;
        find(s, "s-rs-empty")
    })
    .unwrap();
}
