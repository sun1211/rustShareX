//! The app draws no frame while nothing on screen moves (plan v6 card C2; gate T2c).
//!
//! Spec: card C2 test first: "`five_seconds_after_start_no_frame_is_drawn`: `ui.inspect` frame counter delta == 0 over 5 s with
//! the main window open, then with a toast open until it expires, then 5 s again". The counter is the number of egui passes of
//! every viewport (`passes` of the control bridge); one frame of the toast is a burst of three passes (the main window's, the
//! toast's and egui's second one), so the fade is judged by the spacing of the bursts: the card's "33 ± 5 ms". A toast draws no
//! frame while it is only shown, one every 33 ms while it fades, and none after it closed. A reading of the counter does not
//! itself draw a frame.
//! Run: `cargo xtask e2e --suite idle_frames`.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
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

/// The gaps in milliseconds between the frames drawn during `window`: the counter is read every 5 ms, and passes within 15 ms of
/// each other are one frame.
fn frame_gaps(session: &mut Session, window: Duration) -> Result<Vec<u128>, String> {
    let start = Instant::now();
    let mut last = passes(session)?;
    let mut frame_at: Option<u128> = None;
    let mut last_change: Option<u128> = None;
    let mut gaps = Vec::new();
    // Read the counter until the window is over
    while start.elapsed() < window {
        let now = passes(session)?;
        // A change of the counter is a pass; the first one after a quiet 15 ms starts a new frame
        if now != last {
            let at = start.elapsed().as_millis();
            // Only a pass that follows a quiet spell opens a frame
            if last_change.is_none_or(|previous| at - previous > 15) {
                // The time since the previous frame opened is one gap
                if let Some(previous) = frame_at {
                    gaps.push(at - previous);
                }
                frame_at = Some(at);
            }
            last_change = Some(at);
            last = now;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    Ok(gaps)
}

/// Covers: [C2-5] [T2c] five seconds after the app is up and idle no frame is drawn.
#[test]
#[ignore = "quiet environment only (row N-28): run it with `cargo xtask e2e --quiet --suite idle_frames`"]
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

/// Sleeps until `seconds` after `since`.
fn sleep_until(since: Instant, seconds: f64) {
    let wanted = Duration::from_secs_f64(seconds);
    // Nothing to wait for when the time has passed
    if let Some(left) = wanted.checked_sub(since.elapsed()) {
        std::thread::sleep(left);
    }
}

/// Covers: [C2-2] [C2-3] [T2c] a toast draws no frame while it is only shown, one every 33 ms while it fades, none after.
#[test]
#[ignore = "quiet environment only (row N-28): run it with `cargo xtask e2e --quiet --suite idle_frames`"]
fn a_toast_draws_frames_only_while_it_fades() {
    run_test(&APP, &options(), "idle_frames", "toast", |s| {
        when_idle(&mut s.client)?;
        std::thread::sleep(Duration::from_secs(2));
        // A toast that is shown for 6 s and then fades for 3 s; every phase below is timed from this moment
        let shown_at = Instant::now();
        trigger_job(
            &mut s.client,
            "notifications.show",
            json!({
                "context": { "title": "ShareX", "text": "Done" },
                "settings": { "toastWindowDuration": 6.0, "toastWindowFadeDuration": 3.0 },
            }),
        )?;
        wait_for(Duration::from_secs(10), "the toast window", || {
            s.client.inspect("toast").ok().map(|_| ())
        })?;
        // Its first frames place the window; from 1.5 s to 4.5 s it only waits
        sleep_until(shown_at, 1.5);
        let shown_from = passes(s)?;
        sleep_until(shown_at, 4.5);
        let shown_to = passes(s)?;
        // Nothing may be drawn while the toast only waits
        if shown_to != shown_from {
            // The failure names the count
            return Err(format!(
                "{} frames were drawn in 3 seconds of a toast that only waits",
                shown_to - shown_from
            ));
        }
        // The fade runs from 6 s to 9 s; 2 s of it are measured, from 6.5 s
        sleep_until(shown_at, 6.5);
        let mut gaps = frame_gaps(s, Duration::from_secs(2))?;
        gaps.sort_unstable();
        let median = gaps.get(gaps.len() / 2).copied().unwrap_or(0);
        println!(
            "fade: {} frames, median gap {median} ms, gaps {gaps:?}",
            gaps.len() + 1
        );
        // About 60 frames in 2 s, 33 ms apart (the card's 33 ± 5 ms)
        if gaps.len() < 40 || !(28..=38).contains(&median) {
            // The failure names the spacing
            return Err(format!(
                "the fade drew {} frames in 2 s with a median gap of {median} ms; 33 ± 5 ms was expected",
                gaps.len() + 1
            ));
        }
        // The toast is gone by 9 s and its last frame by 10.5 s: five quiet seconds from 12 s
        sleep_until(shown_at, 12.0);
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
