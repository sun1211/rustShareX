//! The toast notification window on the real app (S-SHELL-08, S-COM-10; plan B-15, card R5-19; `$TS`
//! `shell-toast.test.ts`).
//!
//! A toast is opened by the `notifications.show` command (the `$TS` cases provoked it with a failed custom-window
//! capture). The pointer pause and the click action need the toast's own hover and click, which the control channel
//! cannot address yet; those two cases are `#[ignore]`d with their owner.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{trigger_job, wait_for};
use sx_e2e_client::session::{FileSession, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

/// The app launch of this file.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// Shows a toast for `seconds` (no fade extra beyond the default) and returns when the command ran.
fn show_toast(client: &mut sx_e2e_client::client::Client, seconds: f64) -> Result<(), String> {
    let shown = trigger_job(
        client,
        "notifications.show",
        json!({
            "context": { "title": "ShareX", "text": "Custom window not found" },
            "durationOverride": seconds,
        }),
    )?;
    assert_eq!(shown["shown"], true, "{shown}");
    Ok(())
}

/// Covers: [S-SHELL-08][S-COM-10][F-CAP-02][F-TASK-12] o1/c01: shows the title and text of the tip under both the toast and its alias root
#[test]
#[ignore = "the toast viewport exposes no widget tree to the control channel: B-30 (windows follow-up) must make it inspectable"]
fn shows_the_title_and_text_of_the_tip_under_both_the_toast_and_its_alias_root() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SHELL-08][S-COM-10][F-CAP-02][F-TASK-12] c02: ends by itself after the duration and the fade
#[test]
fn ends_by_itself_after_the_duration_and_the_fade() {
    run_test(&APP, &options(), "shell_toast", "ends by itself", |s| {
        // 1. One second shown; the default fade follows
        show_toast(&mut s.client, 1.0)?;
        // 2. While it counts down the app keeps repainting
        std::thread::sleep(Duration::from_millis(200));
        assert!(
            s.client.settle(Duration::from_millis(300)).is_err(),
            "the app settled while the toast was on screen"
        );
        // 3. After the timer and the fade the notifications state no longer holds a toast
        wait_for(Duration::from_secs(8), "the toast ended by its timer", || {
            let st = s.client.call("state.inspect", json!({})).ok()?;
            let slice = st["slices"]["sx_feature_notifications::state::NotificationsState"].clone();
            slice["currentId"].is_null().then_some(())
        })?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SHELL-08][S-COM-10][F-CAP-02][F-TASK-12] c03: while the pointer is over the toast the timer is paused; leaving restarts it
#[test]
#[ignore = "the toast's own hover cannot be addressed over the control channel yet: B-30 (windows follow-up) must add a toast pointer hook"]
fn while_the_pointer_is_over_the_toast_the_timer_is_paused_leaving_restarts_it() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SHELL-08][S-COM-10][F-CAP-02][F-TASK-12] c04: a left click runs the configured action; CloseNotification closes the toast
#[test]
#[ignore = "the toast click actions are not wired to the shell yet and the toast log fake does not exist: B-30 (windows follow-up)"]
fn a_left_click_runs_the_configured_action_close_notification_closes_the_toast() {
    panic!("not ported yet: see the ignore reason");
}
