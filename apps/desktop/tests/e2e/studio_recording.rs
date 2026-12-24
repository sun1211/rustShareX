//! E2E of the Studio recording job on the real app (plan v8 K-08; screens S-STU-10, S-STU-12).
//!
//! Original: none (deviation X19). The fake FFmpeg (`fixtures/fake-ffmpeg`) stands for the recording encoder and the region is
//! dragged on the overlay of the one-display fixture, so no real screen is recorded. The editor reads the committed recording
//! of `fixtures/studio` with the FFmpeg of this machine.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use sx_beautify::BackgroundSources;
use sx_e2e_client::harness::{trigger_job, wait_for, when_idle};
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};
use sx_feature_studio::commands::picture_hash;
use sx_feature_studio::decode::FrameSource;
use sx_platform::native::shell::process::NativeProcessRunner;
use sx_raster::RgbaImage;
use sx_studio_model::Editor;
use sx_studio_scene::{SceneRenderer, canvas_size};

static APP: FileSession = OnceLock::new();
/// The recording has an app of its own: it starts without an editor window, which the other tests leave open.
static RECORDING: FileSession = OnceLock::new();

/// A path below `fixtures` or `target` of the repository.
fn repository(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
        .canonicalize()
        .unwrap_or_else(|_| {
            panic!("{path} is missing (`cargo xtask fixtures build-fake-ffmpeg` builds the fake)")
        })
}

fn options() -> SessionOptions {
    let screen = repository("fixtures/display-layouts/single");
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        env: vec![(
            "SHAREX_E2E_FAKE_CAPTURE".to_owned(),
            screen.to_string_lossy().into_owned(),
        )],
        ..SessionOptions::default()
    }
}

/// The recording app: the fake encoder is also the FFmpeg of its settings file, so no way leads to the real one, which would
/// record the real screen.
fn recording_options() -> SessionOptions {
    let config = json!({ "DefaultTaskSettings": settings() });
    SessionOptions {
        seed: vec![("ApplicationConfig.json".to_owned(), config.to_string())],
        ..options()
    }
}

/// The fake encoder and no sound, so nothing real is recorded.
fn settings() -> Value {
    json!({
        "UseDefaultCaptureSettings": false, "UseDefaultAfterCaptureJob": false, "AfterCaptureJob": "SaveImageToFile",
        "CaptureSettings": {
            "ScreenRecordSystemAudio": false, "ScreenRecordShowBar": false,
            "FFmpegOptions": { "OverrideCLIPath": true, "CLIPath": repository("target/fake-ffmpeg/ffmpeg") }
        }
    })
}

/// The label of a node of a window, once it is drawn.
fn label(s: &mut Session, window: &str, id: &str) -> Option<String> {
    let tree = s.client.inspect(window).ok()?;
    let node = tree["nodes"]
        .as_array()?
        .iter()
        .find(|n| n["id"].as_str() == Some(id))?;
    Some(
        node["label"]
            .as_str()
            .or_else(|| node["value"].as_str())
            .unwrap_or_default()
            .to_owned(),
    )
}

/// What the editor says about itself.
fn editor(s: &mut Session) -> Result<Value, String> {
    let answer = s
        .client
        .call("engine.execute", json!({ "id": "studio.state", "params": {} }))?;
    // Some versions of the channel wrap the output
    Ok(answer.get("output").cloned().unwrap_or(answer))
}

/// Presses the hotkey's job, as the hotkeys feature does.
fn press(s: &mut Session) -> Result<(), String> {
    let params = json!({ "job": "StudioRecording", "taskSettings": settings() });
    trigger_job(&mut s.client, "jobs.run", params).map(|_| ())
}

/// Session manifests below the personal folder.
fn sessions(s: &Session) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![s.personal_folder.clone()];
    // Walk every folder
    while let Some(folder) = pending.pop() {
        // A folder that cannot be read holds nothing
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path = entry.path();
            // A folder is walked later, a manifest is kept
            if path.is_dir() {
                pending.push(path);
            } else if path.to_string_lossy().ends_with(".session.json") {
                found.push(path);
            }
        }
    }
    found
}

/// E-K08-1: the job asks for a region, records, and a second press stops it; the session is on the disk before the editor
/// opens with its name. The classic after-capture tasks do not run.
/// Covers: [F-RL-REC-01][S-STU-10]
#[test]
fn the_job_records_and_the_editor_opens_on_the_session() {
    run_test(&RECORDING, &recording_options(), "studio_recording", "job", |s| {
        when_idle(&mut s.client)?;
        press(s)?;
        wait_for(Duration::from_secs(15), "the overlay", || label(s, "region-overlay-1", "s-cap-01"))?;
        // Clicks are ignored for 500 ms after the overlay appears
        std::thread::sleep(Duration::from_millis(700));
        s.client.call(
            "ui.drag",
            json!({ "from": { "x": 20.0, "y": 20.0 }, "to": { "x": 220.0, "y": 140.0 }, "viewport": "region-overlay-1" }),
        )?;
        wait_for(Duration::from_secs(20), "the recording", || {
            label(s, "recorder-bar", "rec-state").filter(|state| state == "Recording")
        })
        .map_err(|error| {
            let bar = label(s, "recorder-bar", "rec-state");
            let overlay = label(s, "region-overlay-1", "s-cap-01");
            format!("{error}; bar {bar:?}, overlay {overlay:?}")
        })?;
        let log = std::fs::read_to_string(s.personal_folder.join("fake-ffmpeg.log")).unwrap_or_default();
        assert!(log.contains("part0.mkv"), "the fake encoder did not record: {log}");
        assert!(label(s, "studio", "s-stu-name").is_none(), "the editor is open during the recording");
        press(s)?;
        let name = wait_for(Duration::from_secs(20), "the editor", || {
            // The file has to be there as soon as the window is
            let name = label(s, "studio", "s-stu-name")?;
            assert_eq!(sessions(s).len(), 1, "the editor opened without a session on the disk");
            Some(name)
        })?;
        let manifest = sessions(s).remove(0);
        assert_eq!(manifest.file_name().unwrap().to_string_lossy(), format!("{name}.session.json"));
        let text: Value = serde_json::from_slice(&std::fs::read(&manifest).unwrap()).unwrap();
        let video = manifest.with_file_name(text["videoFileName"].as_str().unwrap());
        assert!(video.is_file(), "{video:?}");
        assert!(manifest.with_file_name(format!("{name}.mkv.cursor.json")).is_file());
        // The fake wrote no real video: the editor says so and stays open
        wait_for(Duration::from_secs(20), "the message", || {
            label(s, "studio", "s-stu-message").filter(|text| text == "The recording could not be opened.")
        })?;
        // Asked for once, by the end of the recording: an earlier opening would show a session that is not there yet
        let state = s.client.call("state.inspect", json!({}))?;
        assert_eq!(state["slices"]["sx_feature_studio::commands::StudioState"]["opens"], 1);
        Ok(())
    })
    .unwrap();
}

/// E-K08-2: a seek to 2.0 s shows exactly the scene drawn from frame 60, and the window draws it.
/// Covers: [F-RL-AP-07][F-RL-AP-08][S-STU-12]
#[test]
fn a_seek_shows_the_scene_of_that_frame() {
    run_test(&APP, &options(), "studio_recording", "seek", |s| {
        let video = repository("fixtures/studio/screen-720p30-10s.mkv");
        trigger_job(&mut s.client, "studio.open", json!({ "path": video }))?;
        wait_for(Duration::from_secs(20), "the first picture", || {
            editor(s).ok().filter(|state| state["previewMs"] == 0)
        })?;
        trigger_job(&mut s.client, "studio.seek", json!({ "ms": 2000 }))?;
        let shown = wait_for(Duration::from_secs(20), "the picture at 2 s", || {
            editor(s).ok().filter(|state| state["previewMs"] == 2000)
        })?;
        // The same picture made here, from the frame with that number
        let program = [
            "/opt/homebrew/bin/ffmpeg",
            "/usr/local/bin/ffmpeg",
            "/usr/bin/ffmpeg",
        ]
        .into_iter()
        .find(|path| std::path::Path::new(path).is_file())
        .expect("an installed FFmpeg");
        let source = FrameSource::open(Arc::new(NativeProcessRunner), program, &video).unwrap();
        let look = Editor::from_value(&Value::Null).frame;
        let canvas = canvas_size(&look, source.size(), Some(960));
        // Without padding the recording fills the canvas
        let frame = source.frame_at(2000, canvas).unwrap();
        assert_eq!(frame.number, 60);
        let frame = RgbaImage::new(canvas.0, canvas.1, frame.rgba.clone()).unwrap();
        let expected = SceneRenderer::new(&look, &BackgroundSources::default(), source.size(), canvas)
            .and_then(|scene| scene.render(&frame, 2000.0, &[]))
            .unwrap();
        assert_eq!(shown["previewHash"], picture_hash(expected.data()));
        wait_for(Duration::from_secs(10), "the position", || {
            label(s, "studio", "s-stu-time").filter(|time| time.starts_with("0:02.0 / 0:10."))
        })?;
        Ok(())
    })
    .unwrap();
}

/// Space plays and pauses in the window. Covers: [F-RL-AP-07][S-STU-12]
#[test]
fn space_plays_and_pauses() {
    run_test(&APP, &options(), "studio_recording", "space", |s| {
        let video = repository("fixtures/studio/screen-720p30-10s.mkv");
        trigger_job(&mut s.client, "studio.open", json!({ "path": video }))?;
        wait_for(Duration::from_secs(20), "the first picture", || {
            editor(s).ok().filter(|state| state["previewMs"] == 0)
        })?;
        // The first press plays
        let space = json!({ "key": "Space", "viewport": "studio" });
        s.client.call("ui.key", space.clone())?;
        wait_for(Duration::from_secs(20), "playback", || {
            editor(s)
                .ok()
                .filter(|state| state["playing"] == true && state["positionMs"].as_u64() > Some(500))
        })?;
        // The second one pauses, and the place stays
        s.client.call("ui.key", space)?;
        let paused = wait_for(Duration::from_secs(5), "the pause", || {
            editor(s).ok().filter(|state| state["playing"] == false)
        })?;
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(editor(s)?["positionMs"], paused["positionMs"]);
        Ok(())
    })
    .unwrap();
}
