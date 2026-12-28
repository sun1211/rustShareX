//! The toast notification window on the real app (S-SHELL-08, S-COM-10; plan B-15, card R5-19; `$TS`
//! `shell-toast.test.ts`).
//!
//! A toast is opened by the `notifications.show` command (the `$TS` cases provoked it with a failed custom-window
//! capture). The pointer pause and the click action need the toast's own hover and click, which the control channel
//! cannot address yet; those two cases are `#[ignore]`d with their owner.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{trigger_job, wait_for, when_idle};
use sx_e2e_client::service_hosts::set_application;
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};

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
        // 2. While it only counts down the toast draws no frame, so the app settles (plan v6 card C2 (3); it asked for a frame
        //    every 16 ms before)
        std::thread::sleep(Duration::from_millis(200));
        assert!(
            s.client.settle(Duration::from_millis(300)).is_ok(),
            "a toast that only counts down kept the app drawing"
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

/// The native windows the app holds now, read from the gauge of plan card R-02 (the main window counts).
fn live_windows(client: &mut sx_e2e_client::client::Client) -> Result<u64, String> {
    sx_e2e_client::harness::app_counters(client)?
        .get("live_ui_objects")
        .copied()
        .ok_or_else(|| "`live_ui_objects` is not listed".to_owned())
}

/// Covers: [U7-05] [RQ-08] a toast window is created when the toast is raised and is gone once the toast has expired: before it
/// and after it the app holds the main window and nothing else (no parked toast or dialog window).
#[test]
fn a_toast_window_is_gone_after_it_expires() {
    run_test(&APP, &options(), "shell_toast", "toast gone", |s| {
        when_idle(&mut s.client)?;
        // 1. Before any toast only the main window exists
        let before = live_windows(&mut s.client)?;
        assert_eq!(
            before, 1,
            "windows alive before a toast: the main window is the only one wanted"
        );
        // 2. While the toast shows, its window exists next to the main one
        show_toast(&mut s.client, 1.0)?;
        wait_for(Duration::from_secs(5), "the toast window", || {
            (live_windows(&mut s.client).ok()? == 2).then_some(())
        })?;
        // 3. After the timer and the fade the toast window is destroyed, not parked
        let mut last = 0;
        wait_for(Duration::from_secs(8), "the toast window is gone", || {
            last = live_windows(&mut s.client).ok()?;
            (last == 1).then_some(())
        })
        .map_err(|e| format!("{e}: the app still holds {last} native windows"))?;
        Ok(())
    })
    .unwrap();
}

/// A copy of the `720p` layout (1280x720 at 1x) whose work area starts 60 points down, like a screen with a menu bar: the
/// OS keeps windows below its menu bar, so a layout that claimed the whole display would be moved by the OS.
fn layout_with_a_menu_bar() -> std::path::PathBuf {
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/display-layouts/720p");
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("toast-placement-layout");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    // The picture of the display is shared as it is
    std::fs::copy(source.join("display-1.png"), folder.join("display-1.png")).unwrap();
    // Only the work area changes: 60 points taken from the top
    let mut layout: Value =
        serde_json::from_str(&std::fs::read_to_string(source.join("layout.json")).unwrap()).unwrap();
    layout["displays"][0]["workArea"] = json!({ "x": 0, "y": 60, "width": 1280, "height": 660 });
    std::fs::write(folder.join("layout.json"), layout.to_string()).unwrap();
    folder
}

/// Covers: [S-SHELL-08][FS-16-01] FR-51: each toast opens where its placement names inside the work area of the display
/// (`$TS` `toastPosition`: 10 point margin, centred between the edges). The fake screen is 1280x720 at 1x with its work
/// area at y 60..720, so the expected corners are plain arithmetic on the 400x68 window (the old picture `s-shell-08`) the OS reports.
#[test]
fn each_toast_opens_where_its_placement_names() {
    // The fake display layout stands in for the OS monitors
    let options = SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        env: vec![(
            "SHAREX_E2E_FAKE_CAPTURE".to_owned(),
            layout_with_a_menu_bar().to_string_lossy().into_owned(),
        )],
        ..SessionOptions::default()
    };
    let mut s = Session::start(&options).unwrap();
    let outcome = (|| -> Result<(), String> {
        // Placement name -> where the window's top-left corner goes for a 400x68 window in the work area 0,60 1280x660:
        // right = 1280 - 400 - 10, bottom = 720 - 68 - 10, centre = (1280 - 400) / 2 and 60 + (660 - 68) / 2
        let rows = [
            ("TopLeft", (10.0, 70.0)),
            ("TopRight", (870.0, 70.0)),
            ("MiddleCenter", (440.0, 356.0)),
            ("BottomRight", (870.0, 642.0)),
            ("BottomLeft", (10.0, 642.0)),
        ];
        // Each toast replaces the one before and is placed again
        for (placement, (x, y)) in rows {
            trigger_job(
                &mut s.client,
                "notifications.show",
                json!({
                    "context": { "title": "ShareX", "text": placement },
                    "settings": { "toastWindowPlacement": placement },
                    "durationOverride": 60.0,
                }),
            )?;
            // The OS reports where it put the window
            let mut last = json!(null);
            let seen = wait_for(
                Duration::from_secs(8),
                &format!("the toast placed at {placement}"),
                || {
                    let state = s
                        .client
                        .call("window.state", json!({ "viewport": "toast" }))
                        .ok()?;
                    last = state.clone();
                    let near =
                        |key: &str, want: f64| state[key].as_f64().is_some_and(|v| (v - want).abs() < 1.5);
                    (near("x", x) && near("y", y)).then_some(())
                },
            );
            seen.map_err(|e| format!("{e}: wanted ({x}, {y}), the window reports {last}"))?;
        }
        Ok(())
    })();
    s.close();
    outcome.unwrap();
}

/// Covers: [S-SHELL-11][F-UI-16][FS-19-06] FR-52: the `DragDropUpload` job opens the drop window with the size, the offset
/// and the alignment of the Drag and drop upload settings (`$TS` `openDropWindow` / `dropWindowBounds`), on the primary
/// display's work area (0,60 1280x660 here); Esc closes it. The window of the OS is read through `window.state`.
#[test]
fn the_drop_window_opens_where_its_settings_name_and_esc_closes_it() {
    // The fake display layout stands in for the OS monitors
    let options = SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        env: vec![(
            "SHAREX_E2E_FAKE_CAPTURE".to_owned(),
            layout_with_a_menu_bar().to_string_lossy().into_owned(),
        )],
        ..SessionOptions::default()
    };
    let mut s = Session::start(&options).unwrap();
    let outcome = (|| -> Result<(), String> {
        // A 400 square, 20 from the top-left corner of the work area
        set_application(
            &mut s.client,
            &[
                ("DropSize", json!(400)),
                ("DropOffset", json!(20)),
                ("DropAlignment", json!("TopLeft")),
            ],
        )?;
        trigger_job(&mut s.client, "jobs.run", json!({ "job": "DragDropUpload" }))?;
        // The OS reports the window at 0 + 20 and 60 + 20 with the size of the setting
        let mut last = json!(null);
        wait_for(Duration::from_secs(20), "the drop window at its place", || {
            let state = s
                .client
                .call("window.state", json!({ "viewport": "drop" }))
                .ok()?;
            last = state.clone();
            let near = |key: &str, want: f64| state[key].as_f64().is_some_and(|v| (v - want).abs() < 1.5);
            (near("width", 400.0) && near("height", 400.0) && near("x", 20.0) && near("y", 80.0))
                .then_some(())
        })
        .map_err(|e| format!("{e}: wanted 400x400 at (20, 80), the window reports {last}"))?;
        // Esc on the window closes it
        s.client.call(
            "ui.key",
            json!({ "key": "Escape", "modifiers": [], "viewport": "drop" }),
        )?;
        wait_for(Duration::from_secs(15), "the drop window closed by Esc", || {
            s.client
                .call("window.state", json!({ "viewport": "drop" }))
                .is_err()
                .then_some(())
        })
    })();
    s.close();
    outcome.unwrap();
}

/// Covers: [S-SHELL-08][F-CAP-07] owner review 2026-12-28 #14: a job that cannot work says why in a toast on the desktop, not only inside
/// the main window: a region that was never set, a window that is not there, and nothing on the clipboard to upload
#[test]
fn a_job_that_cannot_work_says_why_in_a_toast() {
    run_test(&APP, &options(), "shell_toast", "says why", |s| {
        // The capture jobs report from their own thread, as after a hotkey; each text is read from the drawn toast
        for (job, text) in [
            (
                "CustomRegion",
                "No custom region is set, or it is outside the screen. Set it in Task settings.",
            ),
            ("CustomWindow", "No window with the configured title was found."),
        ] {
            trigger_job(&mut s.client, "jobs.run", json!({ "job": job }))?;
            wait_for(Duration::from_secs(10), &format!("the toast of {job}"), || {
                let tree = s.client.inspect("toast").ok()?;
                sx_e2e_client::screens::texts_in(&tree)
                    .iter()
                    .any(|t| t == text)
                    .then_some(())
            })?;
        }
        Ok(())
    })
    .unwrap();
}
