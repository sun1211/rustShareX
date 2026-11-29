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
