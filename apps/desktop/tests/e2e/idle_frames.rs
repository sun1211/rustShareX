//! The app draws no frame while nothing on screen moves (plan v6 card C2; gate T2c).
//!
//! Spec: card C2 test first: "`five_seconds_after_start_no_frame_is_drawn`: `ui.inspect` frame counter delta == 0 over 5 s with
//! the main window open, then with a toast open until it expires, then 5 s again". The counter is the number of egui passes of
//! every viewport (`passes` of the control bridge). A toast draws no frame while it is only shown, about 30 a second while it
//! fades, and none after it closed. A reading of the counter does not itself draw a frame.
//! Run: `cargo xtask e2e --suite idle_frames`.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{trigger_job, wait_for, when_idle};
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

/// The app with the one-display fixture as its screen.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// The number of passes every viewport has run so far (`frame` of `ui.inspect`).
fn passes(session: &mut Session) -> Result<u64, String> {
    session.client.inspect("main")?["frame"]
        .as_u64()
        .ok_or("ui.inspect has no frame counter".to_owned())
}

/// Covers: [C2-5] [T2c] five seconds after the app is up and idle no frame is drawn.
#[test]
fn five_seconds_after_start_no_frame_is_drawn() {
    run_test(&APP, &options(), "idle_frames", "start", |s| {
        when_idle(&mut s.client)?;
        // The start-up passes finish
        std::thread::sleep(Duration::from_secs(3));
        let before = passes(s)?;
        std::thread::sleep(Duration::from_secs(5));
        let after = passes(s)?;
        // Nothing moved, so nothing was drawn
        if after != before {
            return Err(format!(
                "{} frames were drawn in 5 idle seconds ({before} to {after})",
                after - before
            ));
        }
        Ok(())
    })
    .unwrap();
}

/// Covers: [C2-2] [C2-3] [T2c] a toast draws no frame while it is only shown, about 30 a second while it fades, none after.
#[test]
fn a_toast_draws_frames_only_while_it_fades() {
    run_test(&APP, &options(), "idle_frames", "toast", |s| {
        when_idle(&mut s.client)?;
        std::thread::sleep(Duration::from_secs(2));
        // A toast that is shown for 6 s and then fades for 2 s
        trigger_job(
            &mut s.client,
            "notifications.show",
            json!({
                "context": { "title": "ShareX", "text": "Done" },
                "settings": { "toastWindowDuration": 6.0, "toastWindowFadeDuration": 2.0 },
            }),
        )?;
        wait_for(Duration::from_secs(10), "the toast window", || {
            s.client.inspect("toast").ok().map(|_| ())
        })?;
        // Its first frames place the window; a second later it only waits
        std::thread::sleep(Duration::from_secs(1));
        let shown_from = passes(s)?;
        std::thread::sleep(Duration::from_secs(3));
        let shown_to = passes(s)?;
        // Nothing may be drawn while the toast only waits
        if shown_to != shown_from {
            // The failure names the count
            return Err(format!(
                "{} frames were drawn in 3 seconds of a toast that only waits",
                shown_to - shown_from
            ));
        }
        // The 2 s of the fade: about 30 frames a second
        std::thread::sleep(Duration::from_millis(2200));
        let fade_from = passes(s)?;
        std::thread::sleep(Duration::from_secs(2));
        let fade_to = passes(s)?;
        let fade = fade_to - fade_from;
        // The fade is a few dozen frames, not zero and not every frame of a 60 Hz loop
        if !(20..=90).contains(&fade) {
            // The failure names the count
            return Err(format!(
                "the fade drew {fade} frames in 2 s, 30 a second would be 60"
            ));
        }
        // The toast is gone: five quiet seconds
        std::thread::sleep(Duration::from_secs(3));
        let after_from = passes(s)?;
        std::thread::sleep(Duration::from_secs(5));
        let after_to = passes(s)?;
        // Nothing may be drawn once the toast is gone
        if after_to != after_from {
            // The failure names the count
            return Err(format!(
                "{} frames were drawn in 5 seconds after the toast closed",
                after_to - after_from
            ));
        }
        Ok(())
    })
    .unwrap();
}
