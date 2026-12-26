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
use sx_e2e_client::harness::{device_lister, read_application_config, trigger_job, wait_for, when_idle};
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();
static NO_FFMPEG_APP: FileSession = OnceLock::new();
/// The app whose FFmpeg (the only program on its PATH) lists a camera, a microphone and a loopback device.
static DEVICES_APP: FileSession = OnceLock::new();
/// The app of the saved FFmpeg options cases.
static OPTIONS_APP: FileSession = OnceLock::new();

/// One case at a time: the cases share the apps and the one recorder.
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

/// How many devices the fake lists: a camera, a microphone and a loopback. Linux reads the cameras from the kernel, so there the
/// real ones of this machine count instead of the fake one.
fn listed_devices() -> usize {
    // Only Linux has these files
    if !cfg!(target_os = "linux") {
        return 3;
    }
    let cameras = std::fs::read_dir("/dev")
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.strip_prefix("video")
                .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
        })
        .count();
    2 + cameras
}

/// An app whose PATH holds only the fake program that lists devices.
fn devices_options() -> SessionOptions {
    let folder = device_lister(&fake_ffmpeg()).unwrap();
    SessionOptions {
        env: vec![
            ("FAKE_FFMPEG_DEVICES".to_owned(), "1".to_owned()),
            ("PATH".to_owned(), folder),
        ],
        ..options()
    }
}

/// The text of a widget of the viewport (its label, or its value for a text label), when it is drawn.
fn label_of(s: &mut Session, viewport: &str, id: &str) -> Option<String> {
    let tree = s.client.inspect(viewport).ok()?;
    tree["nodes"]
        .as_array()?
        .iter()
        .find(|n| n["id"].as_str() == Some(id))
        .and_then(|n| n["label"].as_str().or(n["value"].as_str()).map(str::to_owned))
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

/// Covers: [S-NEW-06, UI-S-01-17] a recording with no FFmpeg on the system opens the prompt in its own `ffmpeg-missing` window (the old `dialogs.ts` kind); Cancel closes it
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
                .inspect("ffmpeg-missing")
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
                .inspect("ffmpeg-missing")
                .ok()
                .is_some_and(|t| t["nodes"].as_array().is_some_and(|n| !n.is_empty()));
            (!open).then_some(())
        })?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-REC-02, S-REC-03] the FFmpeg options window lists the devices the FFmpeg of the system reports: its status line counts
/// the camera, the microphone and the loopback device of the fake (the screen is not a device)
#[test]
fn the_ffmpeg_options_window_lists_the_devices_ffmpeg_reports() {
    // A failed case poisons the lock; the next one still runs
    let _turn = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    run_test(
        &DEVICES_APP,
        &devices_options(),
        "recording_setup",
        "options-devices",
        |s| {
            when_idle(&mut s.client)?;
            trigger_job(&mut s.client, "recording.open_options", json!({}))?;
            // The window asks for the list when it opens and says how many devices it found
            let wanted = format!("{} capture devices found.", listed_devices());
            wait_for(Duration::from_secs(20), "the device status line", || {
                label_of(s, "ffmpeg-options", "fo-device-status").filter(|text| *text == wanted)
            })?;
            Ok(())
        },
    )
    .unwrap();
}

/// Covers: [F-REC-21, S-REC-02] the setup bar offers the microphone the FFmpeg of the system lists: the button is off while nothing is
/// listed and on once the list is in
#[test]
fn the_setup_bar_offers_the_microphone_ffmpeg_reports() {
    // A failed case poisons the lock; the next one still runs
    let _turn = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    run_test(
        &DEVICES_APP,
        &devices_options(),
        "recording_setup",
        "bar-devices",
        |s| {
            when_idle(&mut s.client)?;
            trigger_job(
                &mut s.client,
                "recording.screen_custom_region",
                json!({ "settings": setup_settings() }),
            )?;
            wait_for(Duration::from_secs(20), "the setup bar", || {
                has(s, "recorder-setup", "rec-setup-record").then_some(())
            })?;
            // The list arrives after the bar opened; the microphone button then names the first microphone
            wait_for(Duration::from_secs(20), "the microphone in the bar", || {
                label_of(s, "recorder-setup", "rec-setup-microphone")
                    .filter(|text| text.contains("Test Microphone"))
            })?;
            click(s, "recorder-setup", "rec-setup-cancel")?;
            Ok(())
        },
    )
    .unwrap();
}

/// The saved FFmpeg options of the default task settings, as the file holds them.
fn saved_options(s: &Session) -> Option<Value> {
    read_application_config(&s.personal_folder)
        .ok()
        .flatten()?
        .get("DefaultTaskSettings")?
        .get("CaptureSettings")?
        .get("FFmpegOptions")
        .cloned()
}

/// Stores FFmpeg options in the default task settings, as the settings window writes them.
fn save_options(s: &mut Session, edits: &[(&str, Value)]) -> Result<(), String> {
    // One `settings.set` per member
    for (member, value) in edits {
        trigger_job(
            &mut s.client,
            "settings.set",
            json!({
                "section": "application",
                "path": format!("DefaultTaskSettings.CaptureSettings.FFmpegOptions.{member}"),
                "value": value,
            }),
        )?;
    }
    Ok(())
}

/// The text of the path box of the FFmpeg options window.
fn path_box(s: &mut Session) -> Option<String> {
    let tree = s.client.inspect("ffmpeg-options").ok()?;
    tree["nodes"]
        .as_array()?
        .iter()
        .find(|n| n["id"].as_str() == Some("fo-path"))
        .and_then(|n| n["value"].as_str().map(str::to_owned))
}

/// Covers: [F-REC-03, S-REC-03] the FFmpeg options window opens on the saved options (the custom path is in its box) and its Reset keeps
/// the saved path and sources while the encoding options go back to the defaults; the file holds that
#[test]
fn the_ffmpeg_options_window_shows_the_saved_options_and_reset_keeps_the_path_and_sources() {
    // A failed case poisons the lock; the next one still runs
    let _turn = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    run_test(
        &OPTIONS_APP,
        &options(),
        "recording_setup",
        "options-saved",
        |s| {
            when_idle(&mut s.client)?;
            save_options(
                s,
                &[
                    ("OverrideCLIPath", json!(true)),
                    ("CLIPath", json!("/opt/e2e/ffmpeg")),
                    ("AudioSource", json!("Mic One")),
                    ("VideoCodec", json!("libx265")),
                ],
            )?;
            // The file is written a moment after the edits; Reset must start from the saved state
            wait_for(Duration::from_secs(20), "the saved options in the file", || {
                saved_options(s)
                    .filter(|o| o.to_string().contains("libx265") && o.to_string().contains("Mic One"))
            })?;
            trigger_job(&mut s.client, "recording.open_options", json!({}))?;
            // 1. The window shows the saved path, not an empty box
            wait_for(Duration::from_secs(20), "the saved path in the window", || {
                path_box(s).filter(|text| text == "/opt/e2e/ffmpeg")
            })?;
            // 2. Reset asks, then restores the encoding options
            click(s, "ffmpeg-options", "fo-reset")?;
            wait_for(Duration::from_secs(10), "the reset question", || {
                has(s, "ffmpeg-options", "fo-reset-confirm-button").then_some(())
            })?;
            click(s, "ffmpeg-options", "fo-reset-confirm-button")?;
            // 3. The file keeps the path and the source and has the default codec again, all under the file's own keys
            let kept = wait_for(Duration::from_secs(20), "the reset options in the file", || {
                saved_options(s)
                    .filter(|o| o.to_string().contains("libx264") && !o.to_string().contains("libx265"))
            })?;
            assert_eq!(
                kept["CLIPath"],
                json!("/opt/e2e/ffmpeg"),
                "the path was lost: {kept}"
            );
            assert_eq!(
                kept["AudioSource"],
                json!("Mic One"),
                "the audio source was lost: {kept}"
            );
            assert_eq!(
                kept["VideoCodec"],
                json!("libx264"),
                "the codec is not the default: {kept}"
            );
            assert!(
                kept.get("cliPath").is_none(),
                "the options carry two spellings of a key: {kept}"
            );
            Ok(())
        },
    )
    .unwrap();
}

/// Covers: [F-REC-03, S-REC-03] Browse… in the options window picks the FFmpeg program through the file dialog and stores it as the path
#[test]
fn browse_in_the_ffmpeg_options_window_stores_the_picked_program() {
    // A failed case poisons the lock; the next one still runs
    let _turn = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    run_test(
        &OPTIONS_APP,
        &options(),
        "recording_setup",
        "options-browse",
        |s| {
            when_idle(&mut s.client)?;
            // The custom path is on (Browse… waits for it), and the dialog's answer is scripted
            save_options(s, &[("OverrideCLIPath", json!(true)), ("CLIPath", json!(""))])?;
            s.client.call(
                "platform.fake.dialogs.answer",
                json!({ "kind": "open", "path": "/opt/e2e/picked-ffmpeg" }),
            )?;
            trigger_job(&mut s.client, "recording.open_options", json!({}))?;
            wait_for(Duration::from_secs(20), "the options window", || {
                has(s, "ffmpeg-options", "fo-browse").then_some(())
            })?;
            click(s, "ffmpeg-options", "fo-browse")?;
            // The picked program is in the box and in the file
            wait_for(Duration::from_secs(20), "the picked path in the window", || {
                path_box(s).filter(|text| text == "/opt/e2e/picked-ffmpeg")
            })?;
            wait_for(Duration::from_secs(20), "the picked path in the file", || {
                saved_options(s).filter(|o| o.to_string().contains("/opt/e2e/picked-ffmpeg"))
            })?;
            Ok(())
        },
    )
    .unwrap();
}

/// Covers: [F-REC-03, S-REC-03] the video tab shows the panel of the saved codec (`$TS` cov-c-ffmpeg-options "NVIDIA: shows preset and tune
/// selects"): the window loads the codec from the settings, and a saved hardware codec stays on the list
#[test]
fn the_video_tab_shows_the_panel_of_the_saved_codec() {
    // A failed case poisons the lock; the next one still runs
    let _turn = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    run_test(
        &OPTIONS_APP,
        &options(),
        "recording_setup",
        "options-codec",
        |s| {
            when_idle(&mut s.client)?;
            save_options(s, &[("VideoCodec", json!("h264_nvenc"))])?;
            trigger_job(&mut s.client, "recording.open_options", json!({}))?;
            wait_for(Duration::from_secs(20), "the options window", || {
                has(s, "ffmpeg-options", "fo-tab-video").then_some(())
            })?;
            click(s, "ffmpeg-options", "fo-tab-video")?;
            // The NVIDIA panel stands for the saved codec; with the default codec it would be the x264 one
            wait_for(Duration::from_secs(20), "the NVIDIA panel", || {
                has(s, "ffmpeg-options", "fo-nvenc").then_some(())
            })?;
            assert!(
                !has(s, "ffmpeg-options", "fo-x264"),
                "the x264 panel is shown for an NVIDIA codec"
            );
            Ok(())
        },
    )
    .unwrap();
}

/// The app whose PATH holds no FFmpeg and whose settings name the fake one (the custom FFmpeg path of the options window).
#[cfg(not(target_os = "linux"))]
static CUSTOM_PATH_APP: FileSession = OnceLock::new();

/// Covers: [F-REC-14, F-REC-02] the device lists come from the FFmpeg the settings name, not only from the PATH
/// Ported: v4/05 FR-30 (a custom FFmpeg path was ignored when the microphone and camera lists were built)
/// Linux builds these lists without FFmpeg (`devices.rs`), so the case has no meaning there.
#[cfg(not(target_os = "linux"))]
#[test]
fn the_device_list_uses_the_custom_ffmpeg_path_of_the_settings() {
    // A failed case poisons the lock; the next one still runs
    let _turn = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // 1. Nothing on the PATH lists devices; the settings point at the fake FFmpeg, which does
    let mut start = no_ffmpeg_options();
    start.env.push(("FAKE_FFMPEG_DEVICES".to_owned(), "1".to_owned()));
    start.seed = vec![(
        "ApplicationConfig.json".to_owned(),
        json!({ "DefaultTaskSettings": { "CaptureSettings": { "FFmpegOptions": {
            "OverrideCLIPath": true, "CLIPath": fake_ffmpeg().to_string_lossy()
        } } } })
        .to_string(),
    )];
    run_test(
        &CUSTOM_PATH_APP,
        &start,
        "recording_setup",
        "custom-path-devices",
        |s| {
            when_idle(&mut s.client)?;
            trigger_job(&mut s.client, "recording.open_options", json!({}))?;
            // 2. The window lists the three devices of the fake FFmpeg
            wait_for(Duration::from_secs(20), "the device status line", || {
                label_of(s, "ffmpeg-options", "fo-device-status")
                    .filter(|text| text == "3 capture devices found.")
            })
            // What the line says instead is the failure
            .map_err(|e| {
                format!(
                    "{e}; the line says {:?}\n{}",
                    label_of(s, "ffmpeg-options", "fo-device-status"),
                    s.log_tail(20)
                )
            })?;
            Ok(())
        },
    )
    .unwrap();
}
