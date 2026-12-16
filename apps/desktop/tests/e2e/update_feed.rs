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

/// The app with the scripted feed on a manual clock (`SHAREX_E2E_FAKE_CLOCK=1`): time passes only by `platform.fake.clock.advance`.
fn options_on_a_manual_clock() -> SessionOptions {
    let mut options = options(Some(r#"{"latestVersion":"77.1.0"}"#));
    options
        .env
        .push(("SHAREX_E2E_FAKE_CLOCK".to_owned(), "1".to_owned()));
    options
}

/// Whether the update window is open.
fn update_window_is_open(s: &mut Session) -> bool {
    s.client.inspect("update-message").is_ok()
}

/// Covers: [UI-F-3-06] On the manual clock the first automatic check (60 s after the start, `STARTUP_DELAY`) does not come by itself and
/// comes when the clock is moved past it: 59 s open no window, one more second opens it with the scripted version.
#[test]
fn the_manual_clock_brings_the_first_automatic_check_only_when_moved() {
    let mut s = Session::start(&options_on_a_manual_clock()).expect("the app starts");
    when_idle(&mut s.client).expect("the app is idle");
    // 1. Real time passes, the manual clock does not: nothing is asked
    std::thread::sleep(Duration::from_secs(3));
    assert!(
        !update_window_is_open(&mut s),
        "the window opened before the clock moved"
    );
    // 2. 59 s are not enough
    s.client
        .call("platform.fake.clock.advance", json!({ "ms": 59_000 }))
        .expect("the clock moves");
    std::thread::sleep(Duration::from_secs(2));
    assert!(!update_window_is_open(&mut s), "the window opened 1 s early");
    // 3. The 60th second brings the check: the window shows the scripted version
    s.client
        .call("platform.fake.clock.advance", json!({ "ms": 1_000 }))
        .expect("the clock moves");
    let texts = wait_for(Duration::from_secs(20), "the update window", || {
        let tree = s.client.inspect("update-message").ok()?;
        Some(sx_e2e_client::screens::texts_in(&tree))
    });
    s.close();
    let texts = texts.expect("the update window opens");
    assert!(texts.iter().any(|t| t.contains("77.1.0")), "{texts:?}");
}

/// Covers: [UI-F-3-07] Without `SHAREX_E2E_FAKE_CLOCK` the call to move the clock says so instead of answering ok.
#[test]
fn moving_the_clock_without_the_switch_is_an_explicit_error() {
    // 1. A plain launch: no manual clock
    let mut s = Session::start(&options(None)).expect("the app starts");
    when_idle(&mut s.client).expect("the app is idle");
    // 2. Moving the clock is refused with the explicit `unsupported` error
    let answer = s.client.call("platform.fake.clock.advance", json!({ "ms": 1 }));
    s.close();
    let error = answer.expect_err("a clock that is not there cannot be moved");
    assert!(error.starts_with("unsupported"), "{error}");
}
