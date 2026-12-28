//! E2E of the recorder bar on the real app (plan B-36/B-40, card R8-04; flow FS-REC, screen S-REC-01).
//!
//! Original: `ScreenRecordForm`. Ported from: `$TS` `apps/desktop/e2e/recording-bar.e2e.ts`. The fake FFmpeg
//! (`fixtures/fake-ffmpeg`) stands for the encoder; the region is the custom region of the task settings, so no real
//! screen is grabbed.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::editor::text_of;
use sx_e2e_client::harness::{input_monitoring_granted, trigger_job, wait_for, when_idle};
use sx_e2e_client::main_window::tasks_of;
use sx_e2e_client::pipeline::{close_pipeline_windows, wait_for_dialog};
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();
/// The app on the one-display fixture screen, for the case that needs a screen whatever the machine's lock state.
static FIXTURE_SCREEN_APP: FileSession = OnceLock::new();

/// One recording at a time: the cases share one app, and a second job would wait for the first.
static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The fake FFmpeg built by `cargo xtask fixtures build-fake-ffmpeg`.
fn fake_ffmpeg() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!(
            "../../target/fake-ffmpeg/ffmpeg{}",
            std::env::consts::EXE_SUFFIX
        ))
        .canonicalize()
        .expect("run `cargo xtask fixtures build-fake-ffmpeg` first")
}

fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// The app with the one-display fixture (320 x 200 at 0, 0) as its screen: a locked Mac lists no display, and a recording of a
/// region on no display never starts.
fn options_on_fixture_screen() -> SessionOptions {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/display-layouts/single")
        .canonicalize()
        .expect("the fixture folder exists");
    SessionOptions {
        env: vec![(
            "SHAREX_E2E_FAKE_CAPTURE".to_owned(),
            fixture.to_string_lossy().into_owned(),
        )],
        ..options()
    }
}

/// Task settings: the fake FFmpeg, a fixed custom region and no after-capture work.
fn settings() -> Value {
    json!({
        "UseDefaultAfterCaptureJob": false, "AfterCaptureJob": "SaveImageToFile",
        "CaptureSettings": {
            "CaptureCustomRegion": { "X": 0, "Y": 0, "Width": 200, "Height": 120 },
            "FFmpegOptions": { "OverrideCLIPath": true, "CLIPath": fake_ffmpeg().to_string_lossy() }
        }
    })
}

/// The text the bar's state label shows, once the bar is drawn (its handle is the first node).
fn bar_state(s: &mut Session) -> Option<String> {
    let tree = s.client.inspect("recorder-bar").ok()?;
    let nodes = tree["nodes"].as_array()?;
    // Not drawn until the handle exists
    nodes.iter().find(|n| n["id"].as_str() == Some("rec-handle"))?;
    let state = nodes.iter().find(|n| n["id"].as_str() == Some("rec-state"));
    Some(
        state
            .and_then(|n| n["label"].as_str().or_else(|| n["value"].as_str()))
            .unwrap_or_default()
            .to_owned(),
    )
}

/// Clicks a widget of the bar (no settle: the recording keeps the engine busy).
fn click_bar(s: &mut Session, id: &str) -> Result<(), String> {
    s.client
        .call("ui.clickId", json!({ "id": id, "viewport": "recorder-bar" }))
        .map(|_| ())
}

/// Whether the bar draws a widget with this id.
fn bar_has(s: &mut Session, id: &str) -> bool {
    s.client
        .inspect("recorder-bar")
        .ok()
        .and_then(|t| {
            t["nodes"]
                .as_array()
                .map(|n| n.iter().any(|x| x["id"].as_str() == Some(id)))
        })
        .unwrap_or(false)
}

/// Media files written since `since` below the recordings folder (the app keeps them under the personal folder's Documents).
fn media_files(personal: &Path, since: std::time::SystemTime) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![personal.join("Documents")];
    // Walk every folder; media files are collected
    while let Some(folder) = pending.pop() {
        // An unreadable folder is skipped
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        // Each entry is a file or a sub-folder
        for entry in entries.flatten() {
            let path = entry.path();
            // A sub-folder is walked later
            if path.is_dir() {
                pending.push(path);
                continue;
            }
            let ext = path.extension().and_then(|e| e.to_str()).map(str::to_lowercase);
            // The final recording extensions, not the `.partN` segments
            let fresh = entry
                .metadata()
                .and_then(|m| m.modified())
                .map(|t| t >= since)
                .unwrap_or(false);
            // Only files this test run produced count
            if fresh && matches!(ext.as_deref(), Some("mp4" | "gif" | "webm" | "mkv")) {
                found.push(path);
            }
        }
    }
    found
}

/// Every FFmpeg run the fake logged in the personal folder, one argv per run.
fn ffmpeg_runs(personal: &Path) -> Vec<Vec<String>> {
    let text = std::fs::read_to_string(personal.join("fake-ffmpeg.log")).unwrap_or_default();
    // One JSON array per line; a line that is not one is skipped
    text.lines()
        .filter_map(|l| serde_json::from_str::<Vec<String>>(l).ok())
        .collect()
}

/// How many recording runs the fake logged after the first `before` runs. A recording reads its input with `-i`; the
/// `-version` probe and the device listing (`-list_devices ... -i ""`) are runs too, so the plain run count says nothing
/// about how many recordings started.
fn recording_runs(personal: &Path, before: usize) -> usize {
    ffmpeg_runs(personal)
        .into_iter()
        .skip(before)
        // Keep the runs that read an input and are no device listing
        .filter(|argv| argv.iter().any(|a| a == "-i") && !argv.iter().any(|a| a == "-list_devices"))
        .count()
}

/// Starts a custom-region recording and waits until the bar draws.
fn start(s: &mut Session) -> Result<(), String> {
    start_with(s, settings())
}

/// Starts a custom-region recording with these task settings and waits until the bar draws.
fn start_with(s: &mut Session, task_settings: Value) -> Result<(), String> {
    when_idle(&mut s.client)?;
    let started = trigger_job(
        &mut s.client,
        "recording.screen_custom_region",
        json!({ "settings": task_settings }),
    )?;
    // The log of the app says why a bar never showed
    wait_for(Duration::from_secs(20), "the recorder bar", || bar_state(s)).map_err(|e| {
        let state = s.client.call("state.inspect", json!({})).unwrap_or_default();
        let mine: Vec<String> = state["slices"]
            .as_object()
            .map(|m| {
                m.iter()
                    .filter(|(k, _)| k.contains("recording"))
                    .map(|(k, v)| format!("{k}={v}"))
                    .collect()
            })
            .unwrap_or_default();
        let tree = s
            .client
            .inspect("recorder-bar")
            .map(|v| v.to_string())
            .unwrap_or_else(|e| e);
        format!(
            "{e}: {started}\n{}\n{}\n{}",
            mine.join("\n"),
            &tree[..tree.len().min(1500)],
            s.log_tail(30)
        )
    })?;
    // The buttons act only once FFmpeg delivered its first frame
    wait_for(Duration::from_secs(20), "the recording state", || {
        bar_state(s).filter(|t| t == "Recording")
    })?;
    Ok(())
}

/// Covers: [S-REC-01] the bar opens for a recording and Stop closes it and keeps the file
#[test]
fn stop_keeps_the_recorded_file_and_closes_the_bar() {
    // A failed case poisons the lock; the next one still runs
    let _turn = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    run_test(&APP, &options(), "recording_bar", "stop", |s| {
        let since = std::time::SystemTime::now();
        start(s)?;
        click_bar(s, "rec-stop")?;
        let personal = s.personal_folder.clone();
        // The file task keeps the recording
        wait_for(Duration::from_secs(20), "the recorded file", || {
            Some(media_files(&personal, since)).filter(|f| !f.is_empty())
        })
        .map_err(|e| {
            let log = std::fs::read_to_string(personal.join("fake-ffmpeg.log")).unwrap_or_default();
            format!("{e}\n{}\n{log}", s.log_tail(20))
        })?;
        // The bar closes with the recording
        wait_for(Duration::from_secs(15), "the bar gone", || {
            bar_state(s).is_none().then_some(())
        })
        .map_err(|e| format!("{e}: bar says {:?}\n{}", bar_state(s), s.log_tail(15)))?;
        Ok(())
    })
    .unwrap();
}

/// Waits for the state label of the bar to read `text`.
fn wait_bar_state(s: &mut Session, text: &str) -> Result<(), String> {
    wait_for(Duration::from_secs(20), &format!("the bar state {text}"), || {
        bar_state(s).filter(|t| t == text)
    })
    .map(|_| ())
}

/// The accessible label of a bar control.
fn bar_label(s: &mut Session, id: &str) -> Option<String> {
    let tree = s.client.inspect("recorder-bar").ok()?;
    let node = tree["nodes"]
        .as_array()?
        .iter()
        .find(|n| n["id"].as_str() == Some(id))?
        .clone();
    node["label"].as_str().map(str::to_owned)
}

/// Covers: [F-REC-01][F-REC-04][F-REC-08][FS-11-01][S-REC-01] the bar has every control, the argv records the region,
/// pause and resume make two segments and Stop joins them into one file
#[test]
fn controls_argv_pause_resume_and_a_joined_file() {
    // A failed case poisons the lock; the next one still runs
    let _turn = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    run_test(&APP, &options(), "recording_bar", "pause", |s| {
        let personal = s.personal_folder.clone();
        let since = std::time::SystemTime::now();
        let before = ffmpeg_runs(&personal).len();
        start(s)?;
        // 1. Every control of the design section is drawn
        for id in [
            "rec-handle",
            "rec-indicator",
            "rec-state",
            "rec-timer",
            "rec-stop",
            "rec-pause",
            "rec-restart",
            "rec-abort",
        ] {
            assert!(bar_has(s, id), "the bar draws no {id}");
        }
        // 2. The argv records the region: macOS grabs the whole screen and crops it, X11 grabs only the region
        let first = ffmpeg_runs(&personal)
            .into_iter()
            .skip(before)
            // The listing of the sound devices reads an (empty) input too
            .find(|a| a.iter().any(|x| x == "-i") && !a.iter().any(|x| x == "-list_devices"))
            .unwrap_or_default()
            .join(" ");
        // One form per screen device
        if cfg!(target_os = "linux") {
            assert!(first.contains("-f x11grab"), "argv: {first}");
            assert!(first.contains("-video_size 200x120"), "argv: {first}");
            assert!(first.contains("+0,0 "), "argv: {first}");
        } else {
            assert!(first.contains("crop=200:120:0:0"), "argv: {first}");
        }
        // 3. Pause shows Paused and the button offers Resume
        click_bar(s, "rec-pause")?;
        wait_bar_state(s, "Paused")?;
        assert_eq!(bar_label(s, "rec-pause").as_deref(), Some("Resume"));
        // 4. Resume records a second segment
        click_bar(s, "rec-pause")?;
        wait_bar_state(s, "Recording")?;
        wait_for(Duration::from_secs(10), "the second segment", || {
            Some(()).filter(|()| ffmpeg_runs(&personal).len() >= before + 2)
        })?;
        // 5. Stop joins the two parts into one file
        click_bar(s, "rec-stop")?;
        wait_for(Duration::from_secs(20), "the concat run", || {
            let joined = ffmpeg_runs(&personal)
                .into_iter()
                .skip(before)
                .any(|argv| argv.iter().any(|a| a == "concat"));
            joined.then_some(())
        })?;
        wait_for(Duration::from_secs(20), "the bar gone", || {
            bar_state(s).is_none().then_some(())
        })?;
        let files = media_files(&personal, since);
        assert_eq!(files.len(), 1, "files: {files:?}");
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-REC-10][S-REC-01] with the confirmation setting Abort asks inline: Cancel keeps recording, Abort ends it
#[test]
fn abort_asks_inline_cancel_keeps_recording_abort_ends_it() {
    // A failed case poisons the lock; the next one still runs
    let _turn = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    run_test(&APP, &options(), "recording_bar", "confirm", |s| {
        let personal = s.personal_folder.clone();
        let since = std::time::SystemTime::now();
        let mut task = settings();
        task["CaptureSettings"]["ScreenRecordAskConfirmationOnAbort"] = json!(true);
        start_with(s, task)?;
        // 1. Abort asks instead of ending the recording
        click_bar(s, "rec-abort")?;
        wait_for(Duration::from_secs(10), "the confirmation", || {
            bar_has(s, "rec-confirm").then_some(())
        })?;
        // 2. Cancel keeps recording
        click_bar(s, "rec-confirm-cancel")?;
        wait_bar_state(s, "Recording")?;
        // 3. Abort and confirm ends it without a file
        click_bar(s, "rec-abort")?;
        wait_for(Duration::from_secs(10), "the confirmation", || {
            bar_has(s, "rec-confirm-abort").then_some(())
        })?;
        click_bar(s, "rec-confirm-abort")?;
        wait_for(Duration::from_secs(15), "the bar gone", || {
            bar_state(s).is_none().then_some(())
        })?;
        assert!(
            media_files(&personal, since).is_empty(),
            "an aborted recording leaves a file"
        );
        Ok(())
    })
    .unwrap();
}

/// Fires the `ExitShareX` job (the tray's Exit asks the same way) and waits for the abort question on the recorder bar.
fn exit_asks_about_the_recording(s: &mut Session) -> Result<(), String> {
    let answer = trigger_job(&mut s.client, "jobs.run", json!({ "job": "ExitShareX" }))?;
    // A refused or unhandled job asks nothing
    if answer["status"] != "dispatched" {
        return Err(format!("ExitShareX was not dispatched: {answer}"));
    }
    wait_for(Duration::from_secs(10), "the exit question on the bar", || {
        bar_has(s, "rec-confirm").then_some(())
    })
}

/// Covers: [FS-01-05][S-REC-01] Exit while recording asks to abort; No keeps the recording and the app running
#[test]
fn exit_while_recording_asks_and_no_keeps_both_running() {
    // A failed case poisons the lock; the next one still runs
    let _turn = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    run_test(&APP, &options(), "recording_bar", "exit-no", |s| {
        start(s)?;
        exit_asks_about_the_recording(s)?;
        // 1. No: the question goes, the recording goes on
        click_bar(s, "rec-confirm-cancel")?;
        wait_bar_state(s, "Recording")?;
        // 2. The app is still there and answers
        s.client.call("window.state", json!({}))?;
        // 3. Stop the recording so the next case starts clean
        click_bar(s, "rec-stop")?;
        wait_for(Duration::from_secs(20), "the bar gone", || {
            bar_state(s).is_none().then_some(())
        })?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [FS-01-05][S-REC-01] Exit while recording and Yes aborts the recording, and the app does not exit in that call
#[test]
fn exit_while_recording_and_yes_aborts_the_recording_but_the_app_stays() {
    // A failed case poisons the lock; the next one still runs
    let _turn = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    run_test(&APP, &options(), "recording_bar", "exit-yes", |s| {
        let (personal, since) = (s.personal_folder.clone(), std::time::SystemTime::now());
        start(s)?;
        exit_asks_about_the_recording(s)?;
        // 1. Yes: the recording is thrown away
        click_bar(s, "rec-confirm-abort")?;
        wait_for(Duration::from_secs(15), "the bar gone", || {
            bar_state(s).is_none().then_some(())
        })?;
        assert!(
            media_files(&personal, since).is_empty(),
            "an aborted recording leaves a file"
        );
        // 2. The app did not exit in this call: it still answers
        std::thread::sleep(Duration::from_millis(1500));
        s.client.call("window.state", json!({}))?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-REC-09][FS-11-09][S-REC-01] Restart throws the recording away and records again from scratch
#[test]
fn restart_records_again_from_scratch() {
    // A failed case poisons the lock; the next one still runs
    let _turn = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    run_test(&APP, &options(), "recording_bar", "restart", |s| {
        let personal = s.personal_folder.clone();
        let since = std::time::SystemTime::now();
        let before = ffmpeg_runs(&personal).len();
        start(s)?;
        // The first recording is the only recording run so far
        assert_eq!(
            recording_runs(&personal, before),
            1,
            "one recording before the restart"
        );
        click_bar(s, "rec-restart")?;
        // 1. A second recording run starts: the restart sets the bar to "Waiting..." before FFmpeg is spawned again. (The plain
        // run count is no proof: the `-version` and `-encoders` probes plus the first recording already make `before + 3`.)
        wait_for(Duration::from_secs(10), "the restarted run", || {
            Some(()).filter(|()| recording_runs(&personal, before) >= 2)
        })?;
        // The bar records again once the restarted run delivered its first frame (Stop acts only then)
        wait_bar_state(s, "Recording")?;
        // 2. Stop keeps one file and needs no join
        click_bar(s, "rec-stop")?;
        let files = wait_for(Duration::from_secs(20), "the recorded file", || {
            Some(media_files(&personal, since)).filter(|f| !f.is_empty())
        })?;
        assert_eq!(files.len(), 1, "files: {files:?}");
        let joined = ffmpeg_runs(&personal)
            .into_iter()
            .skip(before)
            .any(|argv| argv.iter().any(|a| a == "concat"));
        assert!(!joined, "a restart needs no join");
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-REC-01] Abort throws the recording away and closes the bar
#[test]
fn abort_removes_the_recording_and_closes_the_bar() {
    // A failed case poisons the lock; the next one still runs
    let _turn = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    run_test(&APP, &options(), "recording_bar", "abort", |s| {
        let personal = s.personal_folder.clone();
        let since = std::time::SystemTime::now();
        start(s)?;
        click_bar(s, "rec-abort")?;
        // The bar may ask first; the answer is Abort
        if bar_has(s, "rec-confirm-abort") {
            click_bar(s, "rec-confirm-abort")?;
        }
        wait_for(Duration::from_secs(15), "the bar gone", || {
            bar_state(s).is_none().then_some(())
        })
        .map_err(|e| format!("{e}: bar says {:?}\n{}", bar_state(s), s.log_tail(15)))?;
        assert!(
            media_files(&personal, since).is_empty(),
            "an aborted recording leaves a file"
        );
        Ok(())
    })
    .unwrap();
}

/// The name of a file as text.
fn name_of(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Records with these task settings, presses Stop and returns the new media file once the file task finished.
fn record_once(s: &mut Session, task_settings: Value, known: &[PathBuf]) -> Result<PathBuf, String> {
    let since = std::time::SystemTime::now();
    start_with(s, task_settings)?;
    click_bar(s, "rec-stop")?;
    let personal = s.personal_folder.clone();
    // The recording of this run: a media file that is not one of the earlier ones
    let files = wait_for(Duration::from_secs(20), "the recorded file", || {
        let fresh: Vec<PathBuf> = media_files(&personal, since)
            .into_iter()
            .filter(|f| !known.contains(f))
            // The joined file, not the `.partN` segment it is made from
            .filter(|f| !name_of(f).contains(".part"))
            .collect();
        Some(fresh).filter(|f| !f.is_empty())
    })?;
    // The file task of the run is done when the queue is idle
    when_idle(&mut s.client)?;
    Ok(files[0].clone())
}

/// Covers: [F-REC-22][F-PIPE-17] FR-21 / v4/01 G-1 (ADR 0023): a finished recording follows the after-capture flags of its own run:
/// a run that asks for the file path on the clipboard puts it there, a run that only saves leaves the clipboard alone
#[test]
fn a_finished_recording_follows_the_after_capture_flags_of_its_run() {
    // A failed case poisons the lock; the next one still runs
    let _turn = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    run_test(
        &FIXTURE_SCREEN_APP,
        &options_on_fixture_screen(),
        "recording_bar",
        "run flags",
        |s| {
            close_pipeline_windows(&mut s.client)?;
            // 1. A run that only saves: its path is not copied
            let saved = record_once(s, settings(), &[])?;
            let clip = sx_e2e_client::pipeline::read_clipboard(&mut s.client)?
                .text
                .unwrap_or_default();
            assert!(!clip.ends_with(&name_of(&saved)), "the path was copied: {clip:?}");
            // 2. A run that asks for the path on the clipboard: the path of its own file is there
            let mut copying = settings();
            copying["AfterCaptureJob"] = json!("CopyFilePathToClipboard");
            let copied = record_once(s, copying, std::slice::from_ref(&saved))?;
            let clip = sx_e2e_client::pipeline::read_clipboard(&mut s.client)?
                .text
                .unwrap_or_default();
            assert!(
                Path::new(&clip).is_absolute() && clip.ends_with(&name_of(&copied)),
                "the clipboard holds {clip:?}, not the path of {copied:?}"
            );
            Ok(())
        },
    )
    .unwrap();
}

/// The task settings of a recording that asks for the after-capture window when it ends.
fn settings_with_window() -> Value {
    let mut with_window = settings();
    with_window["AfterCaptureJob"] = json!("ShowAfterCaptureWindow, SaveImageToFile");
    with_window
}

/// Records with the window flag on and presses Stop: returns the tree of the after-capture window once it draws.
fn record_until_the_window(s: &mut Session) -> Result<Value, String> {
    start_with(s, settings_with_window())?;
    click_bar(s, "rec-stop")?;
    wait_for_dialog(&mut s.client, "after-capture", "s-pipe-after-continue")
}

/// Covers: [F-REC-22][S-PIPE-01] R-09: a finished recording whose run asks for the after-capture window shows it; Continue with a
/// new name renames the file, and Cancel leaves the file where it is and starts no task
#[test]
fn a_finished_recording_shows_the_after_capture_window_and_its_answer_decides_the_file() {
    // A failed case poisons the lock; the next one still runs
    let _turn = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    run_test(&APP, &options(), "recording_bar", "review", |s| {
        let personal = s.personal_folder.clone();
        let since = std::time::SystemTime::now();
        close_pipeline_windows(&mut s.client)?;
        let rows_before = tasks_of(&mut s.client)?.len();
        // 1. The window opens on the recording with its own name; the file is on disk under that name and nothing ran yet
        let tree = record_until_the_window(s)?;
        let name = tree["nodes"]
            .as_array()
            .and_then(|n| n.iter().find(|n| n["id"].as_str() == Some("s-pipe-after-name")))
            .and_then(|n| n["value"].as_str())
            .unwrap_or_default()
            .to_owned();
        assert!(
            name.starts_with("ScreenRecording-"),
            "the window shows the name {name:?}"
        );
        let own = wait_for(Duration::from_secs(20), "the recorded file", || {
            Some(media_files(&personal, since)).filter(|f| !f.is_empty())
        })?;
        assert_eq!(own.len(), 1, "files: {own:?}");
        assert_eq!(own[0].file_stem().and_then(|n| n.to_str()), Some(name.as_str()));
        // 2. Continue with a new name renames the file: the old name is gone, the typed one is there
        sx_e2e_client::editor::fill(&mut s.client, "after-capture", "s-pipe-after-name", "Holiday")?;
        s.client.call(
            "ui.clickId",
            json!({ "viewport": "after-capture", "id": "s-pipe-after-continue" }),
        )?;
        wait_for(Duration::from_secs(20), "the renamed file", || {
            media_files(&personal, since)
                .iter()
                .any(|f| f.file_name().and_then(|n| n.to_str()) == Some("Holiday.mp4"))
                .then_some(())
        })?;
        assert!(!own[0].exists(), "the old name is still there: {:?}", own[0]);
        when_idle(&mut s.client)?;
        // 3. The next recording asks again; Cancel leaves its file in place and starts no task
        let rows_after_first = tasks_of(&mut s.client)?.len();
        record_until_the_window(s)?;
        let second = wait_for(Duration::from_secs(20), "the second recorded file", || {
            Some(media_files(&personal, since))
                .map(|files| {
                    files
                        .into_iter()
                        .filter(|f| f.file_name().and_then(|n| n.to_str()) != Some("Holiday.mp4"))
                        .collect::<Vec<_>>()
                })
                .filter(|files| !files.is_empty())
        })?;
        s.client.call(
            "ui.clickId",
            json!({ "viewport": "after-capture", "id": "s-pipe-after-cancel" }),
        )?;
        when_idle(&mut s.client)?;
        assert!(second[0].exists(), "Cancel removed the recording {:?}", second[0]);
        assert_eq!(
            tasks_of(&mut s.client)?.len(),
            rows_after_first,
            "Cancel started a task"
        );
        // The first answer's task is the only one this case added
        assert_eq!(rows_after_first, rows_before + 1, "the Continue task is missing");
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-T-27][S-TOOL-25] a recording whose settings ask for the mouse highlighter holds it on while it records: the
/// highlighter window offers "Keep highlighting after recording", and after Stop it offers "Start highlighting" again
/// Spec: the original's `BeginRecordingAsync` / `EndRecording` of the mouse highlighter (flow 11 §3). The highlighter needs the
/// global mouse hook, so without the Input Monitoring grant the case ends with a message (NOT VERIFIED on that machine).
#[test]
fn a_recording_with_the_highlighter_flag_turns_it_on_and_off() {
    // A failed case poisons the lock; the next one still runs
    let _turn = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    run_test(&APP, &options(), "recording_bar", "highlighter", |s| {
        // 1. Which branch this machine can show
        if !input_monitoring_granted(&mut s.client)? {
            eprintln!("skipped: no Input Monitoring grant, the highlighter cannot start here");
            return Ok(());
        }
        // 2. A recording that asks for the highlighter
        let mut task_settings = settings();
        task_settings["CaptureSettings"]["ScreenRecordMouseHighlighter"] = json!(true);
        start_with(s, task_settings)?;
        // 3. While it records the highlighter is held on, not started by the user
        trigger_job(&mut s.client, "tools_screen.highlighter.open", json!({}))?;
        wait_for(Duration::from_secs(10), "the held highlighter", || {
            (text_of(&mut s.client, "mouse-highlighter", "mh-toggle") == "Keep highlighting after recording")
                .then_some(())
        })?;
        // 4. Stop ends the recording and lets the highlighter go
        click_bar(s, "rec-stop")?;
        wait_for(Duration::from_secs(20), "the highlighter released", || {
            (text_of(&mut s.client, "mouse-highlighter", "mh-toggle") == "Start highlighting").then_some(())
        })
    })
    .unwrap();
}
