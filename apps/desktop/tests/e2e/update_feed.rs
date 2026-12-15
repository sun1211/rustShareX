//! The scripted update feed of the e2e build (`SHAREX_E2E_FAKE_UPDATE`, `$TS` `fake-update-port.ts`): with the switch a check finds the
//! scripted release and the update window (S-COM-08) opens with its version; without it a build with no feed repository asks nobody.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::time::Duration;
use sx_e2e_client::harness::{trigger_job, wait_for, when_idle};
use sx_e2e_client::session::{Session, SessionOptions};

/// The app launch of this file: the update window is the shell's `update-message` viewport.
fn options(feed: Option<&str>) -> SessionOptions {
    let mut env = Vec::new();
    // Only a scripted launch carries the switch
    if let Some(feed) = feed {
        env.push(("SHAREX_E2E_FAKE_UPDATE".to_owned(), feed.to_owned()));
    }
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        env,
        ..SessionOptions::default()
    }
}

/// Covers: [UI-F-3-01] With `SHAREX_E2E_FAKE_UPDATE={"latestVersion":"77.1.0"}` a check opens the update window with that version.
#[test]
fn a_scripted_feed_opens_the_update_window_with_its_version() {
    let mut s = Session::start(&options(Some(r#"{"latestVersion":"77.1.0"}"#))).expect("the app starts");
    when_idle(&mut s.client).expect("the app is idle");
    trigger_job(&mut s.client, "update.check", json!({ "manual": false })).expect("the check runs");
    // The window opens, and it shows the scripted version as the latest one
    let texts = wait_for(Duration::from_secs(20), "the update window", || {
        let tree = s.client.inspect("update-message").ok()?;
        Some(sx_e2e_client::screens::texts_in(&tree))
    });
    s.close();
    let texts = texts.expect("the update window opens");
    assert!(
        texts.iter().any(|t| t.contains("77.1.0")),
        "the window does not show 77.1.0: {texts:?}"
    );
}

/// Covers: [UI-F-3-02] Without the switch (and with no feed repository) a check opens no window.
#[test]
fn without_the_switch_a_check_opens_no_update_window() {
    let mut s = Session::start(&options(None)).expect("the app starts");
    when_idle(&mut s.client).expect("the app is idle");
    trigger_job(&mut s.client, "update.check", json!({ "manual": false })).expect("the check runs");
    // Give the check time to finish, then look for the window
    let _ = s.client.settle(Duration::from_secs(5));
    std::thread::sleep(Duration::from_secs(2));
    let opened = s.client.inspect("update-message").is_ok();
    s.close();
    assert!(!opened, "an update window opened without a scripted feed");
}
