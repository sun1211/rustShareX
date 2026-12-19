//! The app draws no frame while nothing on screen moves (plan v6 card C2; gate T2c).
//!
//! Spec: card C2 test first: "`five_seconds_after_start_no_frame_is_drawn`: `ui.inspect` frame counter delta == 0 over 5 s with
//! the main window open, then with a toast open until it expires, then 5 s again". The counter is the number of egui passes of
//! every viewport (`passes` of the control bridge); one frame of the toast is a burst of three passes (the main window's, the
//! toast's and egui's second one), so the fade is judged by the spacing of the bursts: the card's "33 ± 5 ms". A toast draws no
//! frame while it is only shown, one every 33 ms while it fades, and none after it closed. A reading of the counter does not
//! itself draw a frame.
//! Card G4 (row U-05): a window that another app covers draws no frame either, even while a task keeps asking for them.
//! Run: `cargo xtask e2e --suite idle_frames`.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use sx_e2e_client::harness::{trigger_job, wait_for, when_idle};
use sx_e2e_client::mock_http::MockReply;
use sx_e2e_client::pipeline::{configure_pipeline, start_capture};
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

/// A launch of its own for the covered-window case: a held upload needs a custom uploader on the provider mock.
static COVERED_APP: FileSession = OnceLock::new();

/// The app of the covered-window case: the one-display fixture as the screen, a custom image uploader on the provider mock, and
/// `-NSAppSleepDisabled YES` so macOS does not slow the app down for being covered (that would stop frames for the wrong reason).
fn covered_options() -> SessionOptions {
    let layout = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/display-layouts/single")
        .canonicalize()
        .expect("the fixture folder exists");
    // One custom uploader that posts to the provider mock
    let list = json!([{
        "Version": "17.0.0", "Name": "e2e", "DestinationType": "ImageUploader",
        "RequestMethod": "POST", "RequestURL": "https://uploads.example.test/upload",
        "Body": "MultipartFormData", "FileFormName": "file", "URL": "{json:link}"
    }]);
    let document = json!({ "CustomUploadersList": list, "CustomImageUploaderSelected": 0 });
    SessionOptions {
        args: vec!["-NSAppSleepDisabled".to_owned(), "YES".to_owned()],
        env: vec![(
            "SHAREX_E2E_FAKE_CAPTURE".to_owned(),
            layout.to_string_lossy().into_owned(),
        )],
        seed: vec![("UploadersConfig.json".to_owned(), document.to_string())],
        mock_providers: true,
        ..options()
    }
}

/// The passes every viewport ran during `window` (the counter read before and after).
fn passes_during(session: &mut Session, window: Duration) -> Result<u64, String> {
    let before = passes(session)?;
    std::thread::sleep(window);
    Ok(passes(session)?.saturating_sub(before))
}

/// Compiles `tests/e2e/support/occluder.swift` (a solid window of a separate process, drawn over a given rectangle) into a
/// binary of its own, so that putting the window up later takes milliseconds and not the seconds `swift` needs to compile it.
fn build_occluder() -> Result<PathBuf, String> {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/e2e/support/occluder.swift");
    let binary = std::env::temp_dir().join(format!("sx-occluder-{}", std::process::id()));
    let status = Command::new("swiftc")
        .arg(&source)
        .arg("-o")
        .arg(&binary)
        .status()
        .map_err(|e| format!("swiftc: {e}"))?;
    // A failed compile leaves no binary to run
    if !status.success() {
        return Err(format!("swiftc could not compile the covering window: {status}"));
    }
    Ok(binary)
}

/// The covering window of another process; dropping it ends the helper, so a failed assertion cannot leave it on the screen.
struct Cover(Child);

impl Drop for Cover {
    fn drop(&mut self) {
        // The helper is this test's own process
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Puts the helper's window over `outer` (x, y, width, height in points) and returns when it says it is on the screen.
fn cover(binary: &Path, outer: &[f64]) -> Result<Cover, String> {
    let mut child = Command::new(binary)
        .args(outer.iter().map(|v| v.round().to_string()))
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("the covering window did not start: {e}"))?;
    // The guard comes first, so the helper ends on every path below
    let stdout = child.stdout.take().ok_or("the covering window has no output")?;
    let guard = Cover(child);
    let mut line = String::new();
    BufReader::new(stdout)
        .read_line(&mut line)
        .map_err(|e| format!("the covering window's first line: {e}"))?;
    // It prints `ready` once its window is up
    if line.trim() != "ready" {
        return Err(format!("the covering window said `{}`, not `ready`", line.trim()));
    }
    Ok(guard)
}

/// Covers: [G4] [T2c] a window that another app covers draws no frame, though a held upload asks for one every second: the
/// counter runs while the window is in view, stands still for 5 s while a window of another process is over it, and runs
/// again when that window is gone (the two readings in view make the reading under the cover mean something).
#[test]
#[ignore = "quiet environment only (row N-28): run it with `cargo xtask e2e --quiet --suite idle_frames`"]
fn a_window_covered_by_another_app_draws_no_frames() {
    let occluder = build_occluder().expect("the covering window compiles");
    let outcome = run_test(&COVERED_APP, &covered_options(), "idle_frames", "covered", |s| {
        when_idle(&mut s.client)?;
        // An upload that stays open for a minute: while it runs its clock asks for a frame every second
        s.server.reply(
            "POST /__host/uploads.example.test/upload",
            MockReply {
                body: br#"{"link":"https://cdn.example.test/a.png"}"#.to_vec(),
                delay: Some(Duration::from_secs(60)),
                ..MockReply::default()
            },
        );
        configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
        trigger_job(
            &mut s.client,
            "tasks.configure_upload",
            json!({ "imageDestination": "CustomImageUploader", "afterUpload": 0 }),
        )?;
        start_capture(&mut s.client, "SaveImageToFile, UploadImageToHost")?;
        // The window title shows the task's percentage once the upload runs
        wait_for(Duration::from_secs(10), "the held upload", || {
            let state = s.client.call("window.state", json!({})).ok()?;
            state["title"].as_str()?.starts_with("ShareX - ").then_some(())
        })?;
        // The passes of the start-up and of the upload's first moments are over after three seconds, so what is counted
        // below is only what keeps going
        std::thread::sleep(Duration::from_secs(3));
        // In view: the running upload's own clock draws a frame about every second (measured: gaps of 1005 ms), so 5 s show
        // at least three passes; without them a quiet window under a cover would prove nothing
        let in_view = passes_during(s, Duration::from_secs(5))?;
        // A stimulus that has stopped makes the reading under the cover meaningless, so the case ends here
        if in_view < 3 {
            // The message says why, for the one who reads the report
            return Err(format!(
                "{in_view} passes in 5 s with the window in view: the held upload draws nothing, so a quiet window under a cover would prove nothing"
            ));
        }
        // Where the main window is: its top-left corner and the size of its content, in points
        let place = s.client.call("window.state", json!({}))?;
        let number = |key: &str| {
            place[key]
                .as_f64()
                .ok_or(format!("window.state has no `{key}`: {place}"))
        };
        // The cover reaches a few points past the window on every side and 80 points below its content, so the title bar
        // and the corners are covered too: a window is occluded only when none of it is in view
        let outer = [
            number("x")? - 4.0,
            number("y")? - 4.0,
            number("width")? + 8.0,
            number("height")? + 80.0,
        ];
        // Another process's window over it; the guard ends the helper on every path
        let covering = cover(&occluder, &outer)?;
        // The window server tells the app about its occlusion a moment after the cover is up
        std::thread::sleep(Duration::from_secs(2));
        let root_before = s.client.call("window.state", json!({}))?["passes"]
            .as_u64()
            .unwrap_or(0);
        let covered = passes_during(s, Duration::from_secs(5))?;
        let root_covered = s.client.call("window.state", json!({}))?["passes"]
            .as_u64()
            .unwrap_or(0)
            - root_before;
        // What the OS told the app meanwhile; read now, while the cover is still up, for the message below. A window that ran
        // no pass keeps the value of its last pass, so `false` here is the normal answer of an app that stopped drawing
        let state_covered = s.client.call("window.state", json!({}))?;
        let told = state_covered["occluded"].clone();
        let windows = state_covered["windows"].clone();
        // Uncovered again: the app must draw again, or "no frames" would just be a hung app
        drop(covering);
        std::thread::sleep(Duration::from_secs(1));
        let back = passes_during(s, Duration::from_secs(5))?;
        // Nothing may be drawn under the cover
        if covered != 0 {
            return Err(format!(
                "{covered} passes in 5 s with the window covered by another app, {root_covered} of them the main window's own (its `occluded` as its last pass saw it: {told}; the windows: {windows})"
            ));
        }
        // The app is alive and draws once it can be seen
        if back < 3 {
            return Err(format!(
                "{back} passes in 5 s after the cover went: the app does not draw again"
            ));
        }
        Ok(())
    });
    // The compiled helper is this test's own file
    let _ = std::fs::remove_file(&occluder);
    outcome.unwrap();
}
