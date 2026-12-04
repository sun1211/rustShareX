//! E2E of the recorder's setup bar, FFmpeg options window and FFmpeg-missing prompt on the real app (plan B-40,
//! card R8-09; screens S-REC-02, S-REC-03, S-NEW-06).
//!
//! Original: `ScreenRecordForm` setup, `FFmpegOptionsForm`, `FFmpegDownloader`. Ported from: `$TS`
//! `apps/desktop/e2e/recorder-setup.test.ts` (opens first, Cancel records nothing, Record continues),
//! `recording-options.test.ts`/`cov-c-ffmpeg-options.test.ts` (the window opens) and `ffmpeg-missing.test.ts`
//! (the prompt opens when no FFmpeg is found, Cancel closes it). The fake FFmpeg stands for the encoder.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::editor::text_of;
use sx_e2e_client::harness::{trigger_job, wait_for, when_idle};
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();
static NO_FFMPEG_APP: FileSession = OnceLock::new();

/// One case at a time: the cases share the apps and the one recorder.
static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The fake FFmpeg built by `cargo xtask fixtures build-fake-ffmpeg`.
fn fake_ffmpeg() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/fake-ffmpeg/ffmpeg")
        .canonicalize()
        .expect("run `cargo xtask fixtures build-fake-ffmpeg` first")
}

fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// An app whose PATH holds no program, so no FFmpeg is found.
fn no_ffmpeg_options() -> SessionOptions {
    let empty = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/e2e/empty-path");
    std::fs::create_dir_all(&empty).expect("the empty PATH folder");
    SessionOptions {
        env: vec![(
            "PATH".to_owned(),
            empty
                .canonicalize()
                .expect("exists")
                .to_string_lossy()
                .into_owned(),
        )],
        ..options()
    }
}

/// Task settings with the setup bar on and the fake FFmpeg.
fn setup_settings() -> Value {
    json!({
        "UseDefaultAfterCaptureJob": false, "AfterCaptureJob": "SaveImageToFile",
        "CaptureSettings": {
            "CaptureCustomRegion": { "X": 0, "Y": 0, "Width": 200, "Height": 120 },
            "ScreenRecordShowBar": true, "ScreenRecordSystemAudio": false, "ScreenRecordMicrophone": false, "ScreenRecordCamera": false,
            "FFmpegOptions": { "OverrideCLIPath": true, "CLIPath": fake_ffmpeg().to_string_lossy() }
        }
    })
}

/// Whether the viewport draws a widget with this id.
fn has(s: &mut Session, viewport: &str, id: &str) -> bool {
    s.client
        .inspect(viewport)
        .ok()
        .and_then(|t| {
            t["nodes"]
                .as_array()
                .map(|n| n.iter().any(|x| x["id"].as_str() == Some(id)))
        })
        .unwrap_or(false)
}

/// Clicks a widget (no settle: a recording keeps the engine busy).
fn click(s: &mut Session, viewport: &str, id: &str) -> Result<(), String> {
    s.client
        .call("ui.clickId", json!({ "id": id, "viewport": viewport }))
        .map(|_| ())
}

/// How many times the fake FFmpeg ran.
fn ffmpeg_runs(s: &Session) -> usize {
    std::fs::read_to_string(s.personal_folder.join("fake-ffmpeg.log")).map_or(0, |t| t.lines().count())
}

/// Covers: [S-REC-02, F-REC-21] with the bar on, the setup bar opens first and nothing records; Cancel ends it
#[test]
fn the_setup_bar_opens_first_and_cancel_records_nothing() {
    // A failed case poisons the lock; the next one still runs
    let _turn = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    run_test(&APP, &options(), "recording_setup", "cancel", |s| {
        when_idle(&mut s.client)?;
        let before = ffmpeg_runs(s);
        trigger_job(
            &mut s.client,
            "recording.screen_custom_region",
            json!({ "settings": setup_settings() }),
        )?;
        // The setup bar draws its Record button and the Cancel one
        wait_for(Duration::from_secs(20), "the setup bar", || {
            has(s, "recorder-setup", "rec-setup-record").then_some(())
        })?;
        assert!(has(s, "recorder-setup", "rec-setup-cancel"), "the bar has Cancel");
        // Nothing records while the bar is open
        assert_eq!(
            ffmpeg_runs(s),
            before,
            "no FFmpeg run while the setup bar is open"
        );
        click(s, "recorder-setup", "rec-setup-cancel")?;
        // Cancel closes the bar and starts nothing
        wait_for(Duration::from_secs(10), "the setup bar gone", || {
            (!has(s, "recorder-setup", "rec-setup-record")).then_some(())
        })?;
        assert!(
            !has(s, "recorder-bar", "rec-handle"),
            "no recorder bar after Cancel"
        );
        assert_eq!(ffmpeg_runs(s), before, "Cancel recorded nothing");
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-REC-02, F-REC-21] Record on the setup bar continues into the recorder bar
#[test]
fn record_on_the_setup_bar_starts_the_recording() {
    // A failed case poisons the lock; the next one still runs
    let _turn = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    run_test(&APP, &options(), "recording_setup", "record", |s| {
        when_idle(&mut s.client)?;
        trigger_job(
            &mut s.client,
            "recording.screen_custom_region",
            json!({ "settings": setup_settings() }),
        )?;
        wait_for(Duration::from_secs(20), "the setup bar", || {
            has(s, "recorder-setup", "rec-setup-record").then_some(())
        })?;
        click(s, "recorder-setup", "rec-setup-record")?;
        // The recorder bar takes over
        wait_for(Duration::from_secs(20), "the recorder bar", || {
            has(s, "recorder-bar", "rec-handle").then_some(())
        })
        .map_err(|e| {
            let state = s.client.call("state.inspect", json!({})).unwrap_or_default();
            let mine: Vec<String> = state["slices"]
                .as_object()
                .map(|m| {
                    m.iter()
                        .filter(|(k, _)| k.contains("ecording"))
                        .map(|(k, v)| format!("{k}={v}"))
                        .collect()
                })
                .unwrap_or_default();
            let bar = s
                .client
                .inspect("recorder-setup")
                .map(|t| t["nodes"].to_string())
                .unwrap_or_default();
            let err = bar.contains("rec-setup-error");
            format!(
                "{e}: {} runs={} setup_open={} error_node={err}",
                mine.join(" "),
                ffmpeg_runs(s),
                bar.contains("rec-setup-record")
            )
        })?;
        // Stop is disabled while the bar says "Waiting..." (FFmpeg has not delivered its first frame): wait for the Recording
        // state first, as `$TS` recorder-setup.test.ts does (`waitState(bar, "recording")`)
        wait_for(Duration::from_secs(20), "the recording state", || {
            (text_of(&mut s.client, "recorder-bar", "rec-state") == "Recording").then_some(())
        })?;
        click(s, "recorder-bar", "rec-stop")?;
        // The bar closes with the recording
        wait_for(Duration::from_secs(20), "the bar gone", || {
            (!has(s, "recorder-bar", "rec-handle")).then_some(())
        })?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-REC-03] the FFmpeg options window opens from its command
#[test]
fn the_ffmpeg_options_window_opens() {
    // A failed case poisons the lock; the next one still runs
    let _turn = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    run_test(&APP, &options(), "recording_setup", "options", |s| {
        when_idle(&mut s.client)?;
        trigger_job(&mut s.client, "recording.open_options", json!({}))?;
        // The window draws its content
        wait_for(Duration::from_secs(20), "the FFmpeg options window", || {
            s.client
                .inspect("ffmpeg-options")
                .ok()
                .filter(|t| t["nodes"].as_array().is_some_and(|n| !n.is_empty()))
                .map(|_| ())
        })?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-NEW-06, S-COM-09] a recording with no FFmpeg on the system opens the prompt; Cancel closes it
#[test]
fn a_recording_without_ffmpeg_opens_the_prompt_and_cancel_closes_it() {
    // A failed case poisons the lock; the next one still runs
    let _turn = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    run_test(&NO_FFMPEG_APP, &no_ffmpeg_options(), "recording_setup", "missing", |s| {
        when_idle(&mut s.client)?;
        trigger_job(
            &mut s.client,
            "recording.screen_custom_region",
            json!({ "settings": { "UseDefaultAfterCaptureJob": false, "AfterCaptureJob": "SaveImageToFile",
                "CaptureSettings": { "CaptureCustomRegion": { "X": 0, "Y": 0, "Width": 200, "Height": 120 } } } }),
        )?;
        // The prompt window draws; its Cancel button is the way out
        wait_for(Duration::from_secs(30), "the FFmpeg prompt", || {
            s.client
                .inspect("downloader")
                .ok()
                .filter(|t| t["nodes"].as_array().is_some_and(|n| !n.is_empty()))
                .map(|t| t["nodes"].clone())
        })
        .map_err(|e| format!("{e}\n{}", s.log_tail(20)))?;
        // The Cancel answer ends the prompt
        s.client.call("engine.execute", json!({ "id": "ffmpeg.answer", "params": { "choice": "cancel" } }))?;
        wait_for(Duration::from_secs(10), "the prompt gone", || {
            // A closed window cannot be inspected or has no nodes
            let open = s
                .client
                .inspect("downloader")
                .ok()
                .is_some_and(|t| t["nodes"].as_array().is_some_and(|n| !n.is_empty()));
            (!open).then_some(())
        })?;
        Ok(())
    })
    .unwrap();
}
