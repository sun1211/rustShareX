//! E2E of the Studio recording job on the real app (plan v8 K-08; screens S-STU-10, S-STU-12).
//!
//! Original: none (deviation X19). The fake FFmpeg (`fixtures/fake-ffmpeg`) stands for the recording encoder and the region is
//! dragged on the overlay of the one-display fixture, so no real screen is recorded. The editor reads the committed recording
//! of `fixtures/studio` with the FFmpeg of this machine.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

#[path = "task_support.rs"]
mod task_support;

use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use sx_beautify::BackgroundSources;
use sx_e2e_client::harness::{trigger_job, wait_for, when_idle};
use sx_e2e_client::hotkeys::{
    add_workflow, click, open_hotkeys, press as press_key, saved_workflows, wait_registered,
};
use sx_e2e_client::mock_http::MockReply;
use sx_e2e_client::pipeline::press_accelerator;
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};
use sx_feature_studio::commands::picture_hash;
use sx_feature_studio::decode::FrameSource;
use sx_platform::native::shell::process::NativeProcessRunner;
use sx_raster::RgbaImage;
use sx_studio_model::{Editor, ExportFormat, ExportPrefs};
use sx_studio_scene::{SceneRenderer, Shot, canvas_size};
use task_support::{FILE_ROUTE, IMG_ROUTE, set, uploaders_document};

/// The mark-zoom key as the app registers it.
const MARK_KEY: &str = "CmdOrCtrl+Alt+Z";

static APP: FileSession = OnceLock::new();
/// The recording has an app of its own: it starts without an editor window, which the other tests leave open.
static RECORDING: FileSession = OnceLock::new();
/// So have the entry points: each test counts the sessions of its own app.
static TRAY: FileSession = OnceLock::new();
static HOTKEY: FileSession = OnceLock::new();
static PICKER: FileSession = OnceLock::new();
static PILL: FileSession = OnceLock::new();
static LEFT_OUT: FileSession = OnceLock::new();
static WEBCAM: FileSession = OnceLock::new();
static LOST: FileSession = OnceLock::new();
#[cfg(target_os = "macos")]
static CLICKS: FileSession = OnceLock::new();
/// The place of the dashed frame around the area of [`pick_low_area`].
const FRAME: [f64; 4] = [17.0, 57.0, 206.0, 126.0];
static WHOLE: FileSession = OnceLock::new();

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
    let mut options = options();
    options.seed = vec![("ApplicationConfig.json".to_owned(), config.to_string())];
    // The answers of this machine must not decide whether Record asks about clicks
    options.env.push((
        "SHAREX_E2E_PERMISSIONS".to_owned(),
        r#"{"accessibility":"granted","input-monitoring":"granted","screen-recording":"granted"}"#.to_owned(),
    ));
    options
}

/// The fake encoder and no sound, so nothing real is recorded.
fn settings() -> Value {
    json!({
        "UseDefaultCaptureSettings": false, "UseDefaultAfterCaptureJob": false, "AfterCaptureJob": "SaveImageToFile",
        "CaptureSettings": {
            "ScreenRecordSystemAudio": false, "ScreenRecordShowBar": false,
            "FFmpegOptions": { "OverrideCLIPath": true, "CLIPath": repository(&format!("target/fake-ffmpeg/ffmpeg{}", std::env::consts::EXE_SUFFIX)) }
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
        pick_source(s, pick_low_area)?;
        assert_eq!(pill(s, "source"), Some("Source: Area 200 × 120".to_owned()));
        press_pill(s, "record")?;
        wait_recording(s)?;
        // The dashed frame lies 3 points outside the area on every side, or it is in the video
        let place = |s: &mut Session| -> Option<Vec<f64>> {
            let frame = json!({ "viewport": "recorder-border" });
            let frame = s.client.call("window.state", frame).ok()?;
            let sides = ["x", "y", "width", "height"];
            sides.iter().map(|side| frame[side].as_f64()).collect()
        };
        wait_for(Duration::from_secs(5), "the frame around the area", || {
            (place(s)? == FRAME).then_some(())
        })
        .map_err(|error| format!("{error}: {:?}", place(s)))?;
        assert!(
            label(s, "recorder-bar", "rec-state").is_none(),
            "the classic bar is open beside the pill"
        );
        let log = std::fs::read_to_string(s.personal_folder.join("fake-ffmpeg.log")).unwrap_or_default();
        assert!(
            log.contains("part0.mkv"),
            "the fake encoder did not record: {log}"
        );
        assert!(
            label(s, "studio", "s-stu-name").is_none(),
            "the editor is open during the recording"
        );
        // The mark-zoom key exists only now
        assert!(press_accelerator(&mut s.client, MARK_KEY)?);
        press(s)?;
        let name = wait_for(Duration::from_secs(20), "the editor", || {
            // The file has to be there as soon as the window is
            let name = label(s, "studio", "s-stu-name")?;
            assert_eq!(
                sessions(s).len(),
                1,
                "the editor opened without a session on the disk"
            );
            Some(name)
        })?;
        let manifest = sessions(s).remove(0);
        assert_eq!(
            manifest.file_name().unwrap().to_string_lossy(),
            format!("{name}.session.json")
        );
        let text: Value = serde_json::from_slice(&std::fs::read(&manifest).unwrap()).unwrap();
        let video = manifest.with_file_name(text["videoFileName"].as_str().unwrap());
        assert!(video.is_file(), "{video:?}");
        let telemetry =
            std::fs::read_to_string(manifest.with_file_name(format!("{name}.mkv.cursor.json"))).unwrap();
        assert_eq!(telemetry.matches("manual-zoom").count(), 1, "{telemetry}");
        assert!(
            !press_accelerator(&mut s.client, MARK_KEY)?,
            "the mark-zoom key outlives the recording"
        );
        // The fake wrote no real video: the editor says so and stays open
        wait_for(Duration::from_secs(20), "the message", || {
            label(s, "studio", "s-stu-message").filter(|text| text == "The recording could not be opened.")
        })?;
        // Asked for once, by the end of the recording: an earlier opening would show a session that is not there yet
        let state = s.client.call("state.inspect", json!({}))?;
        assert_eq!(
            state["slices"]["sx_feature_studio::commands::StudioState"]["opens"],
            1
        );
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
            .and_then(|scene| scene.render(&frame, &Shot::default(), &[]))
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

/// The id of the tray row `label`, also inside submenus.
fn row_id(rows: &Value, label: &str) -> Option<String> {
    // Depth first
    rows.as_array()?.iter().find_map(|row| {
        // The row itself, or one below it
        if row["label"] == label {
            row["id"].as_str().map(str::to_owned)
        } else {
            row_id(&row["children"], label)
        }
    })
}

/// The label of a part of the pill, without the marks around inserted values.
fn pill(s: &mut Session, part: &str) -> Option<String> {
    label(s, "studio-hud", &format!("s-stu-01-{part}")).map(|text| text.replace(['\u{2068}', '\u{2069}'], ""))
}

/// Presses a button of the pill.
fn press_pill(s: &mut Session, part: &str) -> Result<(), String> {
    let id = format!("s-stu-01-{part}");
    // A new text makes the pill wider, which moves its buttons: a click goes where the button has come to rest
    let mut last = Value::Null;
    wait_for(Duration::from_secs(5), "the button at rest", || {
        std::thread::sleep(Duration::from_millis(100));
        let tree = s.client.inspect("studio-hud").ok()?;
        let node = tree["nodes"]
            .as_array()?
            .iter()
            .find(|n| n["id"] == id.as_str())?;
        let before = std::mem::replace(&mut last, node["bounds"].clone());
        (before == last).then_some(())
    })?;
    s.client
        .call("ui.clickId", json!({ "viewport": "studio-hud", "id": id }))
        .map(|_| ())
}

/// Presses Source on the pill and picks with `pick` on the overlay.
fn pick_source(s: &mut Session, pick: impl Fn(&mut Session) -> Result<(), String>) -> Result<(), String> {
    wait_for(Duration::from_secs(15), "the pill", || pill(s, "source"))?;
    press_pill(s, "source")?;
    wait_for(Duration::from_secs(15), "the overlay", || {
        label(s, "region-overlay-1", "s-cap-01")
    })?;
    // Clicks are ignored for 500 ms after the overlay appears
    std::thread::sleep(Duration::from_millis(700));
    pick(s)?;
    wait_for(Duration::from_secs(15), "the source on the pill", || {
        pill(s, "source").filter(|text| text.starts_with("Source: ") && !text.contains('…'))
    })
    .map(|_| ())
}

/// What the pill shows, for the text of a failure.
fn pill_now(s: &mut Session) -> String {
    let tree = s.client.inspect("studio-hud").unwrap_or_default();
    let nodes = tree["nodes"].as_array().cloned().unwrap_or_default();
    // Every named part with its words
    let shown = nodes.iter().filter_map(|n| {
        Some(format!(
            "{}={}",
            n["id"].as_str()?,
            n["label"].as_str().or(n["value"].as_str()).unwrap_or_default()
        ))
    });
    shown.collect::<Vec<_>>().join("; ")
}

/// Waits until the pill says that frames are recorded.
fn wait_recording(s: &mut Session) -> Result<(), String> {
    wait_for(Duration::from_secs(20), "the recording", || {
        pill(s, "state").filter(|state| state == "Recording")
    })
    .map(|_| ())
    .map_err(|error| format!("{error}; {}", pill_now(s)))
}

/// Opens the pill with `press`, picks the source with `pick`, records, stops with `press`; ends when the editor shows the session.
fn record(
    s: &mut Session,
    press: impl Fn(&mut Session) -> Result<(), String>,
    pick: impl Fn(&mut Session) -> Result<(), String>,
) -> Result<(), String> {
    let before = sessions(s).len();
    press(s)?;
    pick_source(s, pick)?;
    press_pill(s, "record")?;
    wait_recording(s)?;
    let opened = opens(s)?;
    press(s)?;
    // The window of the recording before may still be there, so its label says nothing
    wait_for(Duration::from_secs(20), "the editor", || {
        opens(s).ok().filter(|now| *now != opened)
    })?;
    wait_for(Duration::from_secs(20), "the window of the editor", || {
        label(s, "studio", "s-stu-name")
    })?;
    // Only the Studio job leaves a session
    wait_for(Duration::from_secs(20), "the session", || {
        (sessions(s).len() == before + 1).then_some(())
    })
}

/// Sends a pointer or key command to the overlay.
fn overlay(s: &mut Session, command: &str, mut params: Value) -> Result<(), String> {
    params["viewport"] = json!("region-overlay-1");
    s.client.call(command, params).map(|_| ())
}

/// Draws the area 20,20 200x120 and confirms it.
fn pick_area(s: &mut Session) -> Result<(), String> {
    overlay(
        s,
        "ui.drag",
        json!({ "from": { "x": 20.0, "y": 20.0 }, "to": { "x": 220.0, "y": 140.0 } }),
    )?;
    overlay(s, "ui.key", json!({ "key": "Enter" }))
}

/// Drags an area of the same size below the menu bar, where macOS leaves the windows as they are, and confirms it.
fn pick_low_area(s: &mut Session) -> Result<(), String> {
    let corners = json!({ "from": { "x": 20.0, "y": 60.0 }, "to": { "x": 220.0, "y": 180.0 } });
    overlay(s, "ui.drag", corners)?;
    overlay(s, "ui.key", json!({ "key": "Enter" }))
}

/// One part of the overlay's state line, such as `selection`.
fn overlay_state(s: &mut Session, part: &str) -> String {
    let line = label(s, "region-overlay-1", "s-cap-01").unwrap_or_default();
    line.split(';')
        .find_map(|field| field.strip_prefix(&format!("{part}=")))
        .unwrap_or_default()
        .to_owned()
}

/// The area of the newest X11 recording in the encoder's log, in the form of the crop filter: `width:height:x:y`.
fn x11_area(log: &str) -> String {
    // One JSON array of arguments per call; only a call that reads the screen counts
    let call: Vec<String> = log
        .lines()
        .rev()
        .filter_map(|line| serde_json::from_str::<Vec<String>>(line).ok())
        .find(|args| args.iter().any(|a| a == "x11grab"))
        .unwrap_or_default();
    // The argument behind `name`
    let value = |name: &str| {
        let at = call.iter().position(|a| a == name);
        at.and_then(|at| call.get(at + 1)).cloned().unwrap_or_default()
    };
    // The first input is the screen: `:0.0+40,30`
    let place = value("-i").split_once('+').map(|(_, p)| p.replace(',', ":"));
    format!(
        "{}:{}",
        value("-video_size").replace('x', ":"),
        place.unwrap_or_default()
    )
}

/// The part of the screen in the last FFmpeg call (`w:h:x:y`) and what the newest session says it is.
fn recorded(s: &Session) -> (String, String) {
    let log = std::fs::read_to_string(s.personal_folder.join("fake-ffmpeg.log")).unwrap_or_default();
    // The numbers behind the last crop filter
    // macOS records the whole screen and crops it; X11 records only the area, whose size and place are options of the screen device
    let crop = if cfg!(target_os = "linux") {
        x11_area(&log)
    } else {
        log.rsplit("crop=")
            .next()
            .and_then(|rest| rest.split(|c: char| c != ':' && !c.is_ascii_digit()).next())
            .unwrap_or_default()
            .to_owned()
    };
    let newest = sessions(s)
        .into_iter()
        .max_by_key(|path| path.metadata().and_then(|m| m.modified()).ok())
        .unwrap();
    let text: Value = serde_json::from_slice(&std::fs::read(newest).unwrap()).unwrap();
    (
        crop,
        text["captureSourceKind"].as_str().unwrap_or_default().to_owned(),
    )
}

/// E-U04-2..4: hover shows the window, a click takes it; a click beside it takes the display; a drag draws an area that can
/// still be adjusted. Covers: [F-RL-REC-08][S-STU-02]
#[test]
fn the_picker_takes_a_window_the_display_or_an_area() {
    let mut with_window = recording_options();
    // One window at 40,30 120x80 on the 320x200 display
    with_window.env.push((
        "SHAREX_E2E_FAKE_WINDOWS".to_owned(),
        r#"{"windows":[
            {"id":"101","title":"Notes","processName":"notes","bounds":{"x":40,"y":30,"width":120,"height":80}},
            {"id":"201","title":"Save","processName":"notes","bounds":{"x":50,"y":40,"width":40,"height":20},"parentId":"101"}],
            "active":"101"}"#
            .to_owned(),
    ));
    run_test(&PICKER, &with_window, "studio_recording", "picker", |s| {
        when_idle(&mut s.client)?;
        // 1. The window, although the pointer is on a control of it
        record(s, press, |s| {
            overlay(s, "ui.hover", json!({ "x": 60.0, "y": 50.0 }))?;
            wait_for(Duration::from_secs(5), "the hovered window", || {
                (overlay_state(s, "hover") == "101").then_some(())
            })?;
            overlay(s, "ui.click", json!({ "x": 60.0, "y": 50.0, "button": "left" }))
        })?;
        assert_eq!(recorded(s), ("120:80:40:30".to_owned(), "window".to_owned()));
        // 2. The display
        record(s, press, |s| {
            overlay(s, "ui.click", json!({ "x": 250.0, "y": 150.0, "button": "left" }))
        })?;
        assert_eq!(recorded(s), ("320:200:0:0".to_owned(), "screen".to_owned()));
        // 3. An area, moved by 10,10 before it is confirmed
        record(s, press, |s| {
            let drag = |from: (f64, f64), to: (f64, f64)| json!({ "from": { "x": from.0, "y": from.1 }, "to": { "x": to.0, "y": to.1 } });
            overlay(s, "ui.drag", drag((200.0, 140.0), (100.0, 40.0)))?;
            assert_eq!(overlay_state(s, "selection"), "100,40,100,100");
            overlay(s, "ui.drag", drag((150.0, 90.0), (160.0, 100.0)))?;
            assert_eq!(overlay_state(s, "selection"), "110,50,100,100");
            click_confirm(s)
        })?;
        assert_eq!(recorded(s), ("100:100:110:50".to_owned(), "screen".to_owned()));
        Ok(())
    })
    .unwrap();
}

/// Presses the overlay's Confirm button.
fn click_confirm(s: &mut Session) -> Result<(), String> {
    s.client
        .call(
            "ui.clickId",
            json!({ "viewport": "region-overlay-1", "id": "region-confirm" }),
        )
        .map(|_| ())
}

/// E-U01-2: the tray entry starts the Studio job. Covers: [F-RL-REC-01]
#[test]
fn the_tray_entry_records_for_the_studio() {
    run_test(&TRAY, &recording_options(), "studio_recording", "tray", |s| {
        // Record through the tray menu, then through the picker
        when_idle(&mut s.client)?;
        record(
            s,
            |s| {
                let menu = s.client.call("tray.menu", json!({}))?;
                let id =
                    row_id(&menu["items"], "Studio recording").ok_or("no Studio row in the tray menu")?;
                s.client.call("tray.pick", json!({ "id": id })).map(|_| ())
            },
            pick_area,
        )
    })
    .unwrap();
}

/// E-U01-3: no key is bound at first; one bound in the settings starts the job. Covers: [F-RL-REC-01]
#[test]
fn a_bound_hotkey_records_for_the_studio() {
    run_test(&HOTKEY, &recording_options(), "studio_recording", "hotkey", |s| {
        open_hotkeys(s)?;
        let defaults = saved_workflows(&s.personal_folder).unwrap_or_default();
        assert!(
            defaults
                .iter()
                .all(|w| w["TaskSettings"]["Job"] != "StudioRecording"),
            "{defaults:?}"
        );
        let row = add_workflow(s, "recording", "StudioRecording")?;
        click(s, &format!("s-hotkeys-key-{row}"))?;
        press_key(s, "K", &["ctrl", "shift"])?;
        wait_registered(s, "Control+Shift+K")?;
        // The key works wherever the focus is
        record(
            s,
            |s| {
                let pressed = press_accelerator(&mut s.client, "Control+Shift+K")?;
                pressed
                    .then_some(())
                    .ok_or_else(|| "the key is not registered".to_owned())
            },
            pick_area,
        )
    })
    .unwrap();
}

/// E-U05-4..6: the time stands still in a pause; starting over throws the old segments away and leaves one session; cancelling
/// throws everything away and opens no editor. Covers: [F-RL-REC-07][S-STU-01]
#[test]
fn the_pill_pauses_restarts_and_cancels() {
    run_test(&PILL, &recording_options(), "studio_recording", "pill", |s| {
        // The pill records an area
        when_idle(&mut s.client)?;
        press(s)?;
        pick_source(s, pick_area)?;
        press_pill(s, "record")?;
        wait_recording(s)?;
        // 1. The pause: the same time a while later
        press_pill(s, "pause")?;
        wait_for(Duration::from_secs(15), "the pause", || {
            pill(s, "state").filter(|state| state == "Paused")
        })?;
        let paused = pill(s, "time");
        std::thread::sleep(Duration::from_millis(1500));
        assert_eq!(pill(s, "time"), paused);
        assert_eq!(pill(s, "pause").as_deref(), Some("Resume"));
        // 2. A second segment, then both are thrown away
        press_pill(s, "pause")?;
        wait_recording(s)?;
        let old = recordings(s);
        assert!(!old.is_empty());
        press_pill(s, "restart")?;
        wait_for(Duration::from_secs(20), "the new start", || {
            (pill(s, "time")? == "00:00:00" && old.iter().skip(1).all(|path| !path.exists())).then_some(())
        })
        .map_err(|error| format!("{error}; {}; {old:?}; {:?}", pill_now(s), recordings(s)))?;
        wait_recording(s)?;
        press_pill(s, "stop")?;
        wait_for(Duration::from_secs(20), "the editor", || {
            label(s, "studio", "s-stu-name")
        })?;
        assert_eq!(sessions(s).len(), 1);
        let left = recordings(s);
        assert_eq!(left.len(), 1, "{left:?}");
        assert!(pill(s, "source").is_none(), "the pill is open beside the editor");
        // 3. The pill keeps the source; the cancelled recording leaves nothing
        let opens = opens(s)?;
        press(s)?;
        wait_for(Duration::from_secs(15), "the source", || {
            pill(s, "source").filter(|text| text == "Source: Area 200 × 120")
        })?;
        press_pill(s, "record")?;
        wait_recording(s)?;
        press_pill(s, "cancel")?;
        wait_for(Duration::from_secs(20), "the idle pill", || pill(s, "record"))?;
        assert_eq!(sessions(s).len(), 1);
        assert_eq!(recordings(s), left);
        assert_eq!(self::opens(s)?, opens, "the editor was opened again");
        Ok(())
    })
    .unwrap();
}

/// The video files below the personal folder.
fn recordings(s: &Session) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![s.personal_folder.clone()];
    // Walk every folder
    while let Some(folder) = pending.pop() {
        // A folder that cannot be read holds nothing
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path = entry.path();
            // A folder is walked later, a video is kept
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|extension| extension == "mkv") {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// How often the editor was asked for.
fn opens(s: &mut Session) -> Result<Value, String> {
    let state = s.client.call("state.inspect", json!({}))?;
    Ok(state["slices"]["sx_feature_studio::commands::StudioState"]["opens"].clone())
}

/// E-U08-2: the chosen microphone is gone and the system refuses its sound: a toast says so and the recording goes on.
/// Covers: [F-RL-REC-12]
#[test]
fn a_missing_sound_is_told_and_the_recording_goes_on() {
    run_test(
        &LEFT_OUT,
        &recording_options(),
        "studio_recording",
        "left out",
        |s| {
            when_idle(&mut s.client)?;
            let mut settings = settings();
            // The fake system has neither
            for (key, value) in [
                ("ScreenRecordSystemAudio", json!(true)),
                ("ScreenRecordMicrophone", json!(true)),
                ("ScreenRecordMicrophoneDeviceId", json!("No such microphone")),
            ] {
                settings["CaptureSettings"][key] = value;
            }
            let params = json!({ "job": "StudioRecording", "taskSettings": settings });
            trigger_job(&mut s.client, "jobs.run", params)?;
            pick_source(s, pick_area)?;
            press_pill(s, "record")?;
            wait_recording(s)?;
            let text = wait_for(Duration::from_secs(5), "the toast", || {
                let tree = s.client.inspect("toast").ok()?;
                let nodes = tree["nodes"].as_array()?;
                let texts = nodes
                    .iter()
                    .filter_map(|n| n["label"].as_str().or(n["value"].as_str()));
                texts.map(str::to_owned).find(|text| text.contains("microphone"))
            })?;
            assert!(
                text.contains("The microphone is not available. Recording without it."),
                "{text}"
            );
            // Only macOS has a sound of its own that can be refused
            if cfg!(target_os = "macos") {
                assert!(
                    text.contains("Computer audio is not available. Recording without it."),
                    "{text}"
                );
            }
            press_pill(s, "stop")?;
            wait_for(Duration::from_secs(20), "the session", || {
                (sessions(s).len() == 1).then_some(())
            })
        },
    )
    .unwrap();
}

/// E-U09-2, E-U09-3: with the camera on, its picture floats in the chosen shape; without it the window is gone.
/// Covers: [F-RL-REC-10][S-STU-04]
/// Linux reads the cameras from the kernel (`/dev/video*`), not from FFmpeg, so there the case needs a real camera.
#[cfg_attr(
    target_os = "linux",
    ignore = "needs a camera of the machine: the fake FFmpeg cannot list one on Linux"
)]
#[test]
fn the_camera_floats_in_the_chosen_shape_until_it_is_off() {
    let mut options = recording_options();
    // The fake lists one camera and delivers its pictures
    options
        .env
        .push(("FAKE_FFMPEG_DEVICES".to_owned(), "1".to_owned()));
    run_test(&WEBCAM, &options, "studio_recording", "webcam", |s| {
        when_idle(&mut s.client)?;
        press(s)?;
        wait_for(Duration::from_secs(10), "the pill", || pill(s, "camera"))?;
        assert!(
            label(s, "studio-webcam", "s-stu-04-picture").is_none(),
            "the camera is off"
        );
        press_pill(s, "camera")?;
        wait_for(Duration::from_secs(10), "the camera in the list", || {
            pill(s, "cam-1")
        })?;
        press_pill(s, "cam-1")?;
        // The default shape, then the others
        for (part, text) in [
            (None, "Camera preview: Circle"),
            (Some("preview-squircle"), "Camera preview: Rounded"),
            (Some("preview-rectangle"), "Camera preview: Rectangle"),
        ] {
            // The first one needs no choice
            if let Some(part) = part {
                press_pill(s, part)?;
            }
            wait_for(Duration::from_secs(10), text, || {
                label(s, "studio-webcam", "s-stu-04-picture").filter(|label| label == text)
            })
            .map_err(|error| format!("{error}; {}", pill_now(s)))?;
        }
        press_pill(s, "cam-off")?;
        wait_for(Duration::from_secs(10), "the end of the preview", || {
            s.client.inspect("studio-webcam").is_err().then_some(())
        })
    })
    .unwrap();
}

/// IT-U10-4: a lost pill does not end the recording; it comes back and still controls it. Covers: [F-RL-REC-13]
#[test]
fn a_closed_pill_leaves_the_recording_alone() {
    run_test(
        &LOST,
        &recording_options(),
        "studio_recording",
        "lost pill",
        |s| {
            when_idle(&mut s.client)?;
            press(s)?;
            pick_source(s, pick_area)?;
            press_pill(s, "record")?;
            wait_recording(s)?;
            // What the close button of the window runs; the control channel can close only the main window
            trigger_job(&mut s.client, "studio.hud_close", json!({}))?;
            // Longer than a frame of the pill
            std::thread::sleep(Duration::from_millis(1000));
            wait_recording(s)?;
            press_pill(s, "stop")?;
            wait_for(Duration::from_secs(20), "the session", || {
                let text = std::fs::read_to_string(sessions(s).first()?).ok()?;
                text.contains(r#""state": "done""#).then_some(())
            })
        },
    )
    .unwrap();
}

/// E-U11-2: without the permission Record asks first; "Record without clicks" starts the recording and the session says so.
/// Covers: [F-RL-REC-15]
#[test]
#[cfg(target_os = "macos")]
fn without_the_permission_record_asks_about_the_clicks() {
    // The app may see the screen but not the mouse buttons
    let mut options = recording_options();
    options.env.retain(|(key, _)| key != "SHAREX_E2E_PERMISSIONS");
    options.env.push((
        "SHAREX_E2E_PERMISSIONS".to_owned(),
        r#"{"accessibility":"denied","input-monitoring":"denied","screen-recording":"granted"}"#.to_owned(),
    ));
    run_test(&CLICKS, &options, "studio_recording", "clicks", |s| {
        // Record asks first
        when_idle(&mut s.client)?;
        press(s)?;
        pick_source(s, pick_area)?;
        press_pill(s, "record")?;
        let button = wait_for(Duration::from_secs(10), "the question", || {
            label(s, "dialog", "s-com-05-opt-1")
        })?;
        assert_eq!(button, "Record without clicks");
        assert!(recordings(s).is_empty(), "it recorded before the answer");
        // Cancel first: nothing starts, and Record asks again
        s.client.call(
            "ui.clickId",
            json!({ "viewport": "dialog", "id": "s-com-05-opt-2" }),
        )?;
        wait_for(Duration::from_secs(10), "the end of the question", || {
            label(s, "dialog", "s-com-05-opt-1").is_none().then_some(())
        })?;
        assert!(pill(s, "record").is_some());
        press_pill(s, "record")?;
        wait_for(Duration::from_secs(10), "the question again", || {
            label(s, "dialog", "s-com-05-opt-1")
        })?;
        s.client.call(
            "ui.clickId",
            json!({ "viewport": "dialog", "id": "s-com-05-opt-1" }),
        )?;
        wait_recording(s)?;
        press_pill(s, "stop")?;
        wait_for(Duration::from_secs(20), "the session", || {
            let text = std::fs::read_to_string(sessions(s).first()?).ok()?;
            text.contains(r#""state": "done""#).then_some(text)
        })
        .map(|text| assert!(text.contains(r#""clicksCaptured": false"#), "{text}"))
    })
    .unwrap();
}

/// The FFmpeg of this machine.
fn real_ffmpeg() -> String {
    let places = [
        "/opt/homebrew/bin/ffmpeg",
        "/usr/local/bin/ffmpeg",
        "/usr/bin/ffmpeg",
    ];
    let found = places
        .into_iter()
        .find(|path| std::path::Path::new(path).is_file());
    found.expect("an installed FFmpeg").to_owned()
}

/// The recording app whose encoder delivers the committed recording instead of a screen; joining, decoding and encoding are real.
fn playing_options() -> SessionOptions {
    let mut options = recording_options();
    // The recording to play
    let media = repository("fixtures/studio/screen-720p30-10s.mkv");
    let media = media.to_string_lossy().into_owned();
    options.env.push(("FAKE_FFMPEG_MEDIA".to_owned(), media));
    options.env.push(("FAKE_FFMPEG_REAL".to_owned(), real_ffmpeg()));
    options
        .seed
        .push(("UploadersConfig.json".to_owned(), uploaders_document()));
    options.mock_providers = true;
    options
}

/// Clicks a widget of the editor.
fn click_editor(s: &mut Session, id: &str) -> Result<(), String> {
    let place = json!({ "viewport": "studio", "id": id });
    s.client.call("ui.clickId", place).map(|_| ())
}

/// Start and end of the blocks of a kind.
fn blocks(s: &mut Session, kind: &str) -> Vec<(i64, i64)> {
    let state = editor(s).unwrap_or_default();
    let all = state["blocks"].as_array().cloned().unwrap_or_default();
    // Each kind has its own list
    let of_kind = all.iter().filter(|block| block["kind"] == kind);
    of_kind
        .map(|block| {
            (
                block["startMs"].as_i64().unwrap(),
                block["endMs"].as_i64().unwrap(),
            )
        })
        .collect()
}

/// Records an area for 9 s and marks a zoom at each of the three times.
fn record_with_marks(s: &mut Session) -> Result<(), String> {
    press(s)?;
    pick_source(s, pick_area)?;
    press_pill(s, "record")?;
    wait_recording(s)?;
    // Far enough apart for three zooms
    for pause in [1000, 3500, 3500] {
        std::thread::sleep(Duration::from_millis(pause));
        assert!(press_accelerator(&mut s.client, MARK_KEY)?);
    }
    std::thread::sleep(Duration::from_millis(1000));
    Ok(())
}

/// E-I02-1: the whole way. A recording with three marks is on the disk before the editor opens; the editor suggests three zooms, gets another
/// background, another cursor and a cut; the exported file goes to the file host as the after-capture task says.
/// Covers: [F-RL-REC-01][F-RL-TL-04][F-RL-EX-01][F-RL-EX-06]
#[test]
fn a_recording_is_edited_exported_and_uploaded() {
    run_test(&WHOLE, &playing_options(), "studio_recording", "whole", |s| {
        when_idle(&mut s.client)?;
        s.server.reply(
            FILE_ROUTE,
            MockReply {
                body: br#"{"link":"https://i.example.test/w.mp4"}"#.to_vec(),
                ..MockReply::default()
            },
        );
        // 1. The recording
        record_with_marks(s)?;
        press_pill(s, "stop")?;
        wait_for(Duration::from_secs(30), "the first picture", || {
            assert!(
                label(s, "studio", "s-stu-name").is_none() || sessions(s).len() == 1,
                "the editor opened without a session on the disk"
            );
            editor(s).ok().filter(|state| state["previewMs"] == 0)
        })?;
        let manifest = sessions(s).remove(0);
        // 2. The edits
        trigger_job(&mut s.client, "studio.edit", json!({ "op": "suggestZooms" }))?;
        assert_eq!(blocks(s, "zoom").len(), 3, "{:?}", blocks(s, "zoom"));
        // An area fills the canvas: a background needs some room to be seen
        let sides = json!({ "top": 20, "right": 20, "bottom": 20, "left": 20 });
        let room = json!({ "op": "setLook", "values": { "padding": sides } });
        trigger_job(&mut s.client, "studio.edit", room)?;
        s.client.settle(Duration::from_secs(10))?;
        let picture = editor(s)?["previewHash"].clone();
        click_editor(s, "s-stu-tool-scene")?;
        click_editor(s, "s-stu-13-background-9")?;
        wait_for(Duration::from_secs(10), "the other background", || {
            let hash = editor(s).ok()?["previewHash"].clone();
            (hash.is_string() && hash != picture).then_some(())
        })?;
        let look = json!({ "op": "setLook", "values": { "cursorStyle": "dot" } });
        trigger_job(&mut s.client, "studio.edit", look)?;
        trigger_job(
            &mut s.client,
            "studio.edit",
            json!({ "op": "splitClip", "at": 5000 }),
        )?;
        assert_eq!(blocks(s, "clip").len(), 2);
        // 3. The export and its task
        set(
            s,
            &[
                ("DefaultTaskSettings.AfterCaptureJob", json!("UploadImageToHost")),
                ("DefaultTaskSettings.FileDestination", json!("CustomFileUploader")),
            ],
        )?;
        click_editor(s, "s-stu-export")?;
        wait_for(Duration::from_secs(10), "the dialog", || {
            label(s, "studio", "s-stu-18-run")
        })?;
        click_editor(s, "s-stu-18-run")?;
        wait_for(Duration::from_secs(90), "the end of the export", || {
            editor(s).ok().filter(|state| state["export"] == "done")
        })?;
        let route = FILE_ROUTE.trim_start_matches("POST ");
        let sent = wait_for(Duration::from_secs(20), "the upload", || {
            s.server
                .received()
                .into_iter()
                .find(|request| request.url.starts_with(route))
        })?;
        let name = manifest
            .file_name()
            .unwrap()
            .to_string_lossy()
            .replace(".session.json", ".mp4");
        let file = std::fs::read(manifest.with_file_name(&name)).unwrap();
        assert!(&file[4..8] == b"ftyp", "no MP4");
        assert!(
            sent.body.windows(file.len()).any(|part| part == file),
            "another file was sent"
        );
        Ok(())
    })
    .unwrap();
}

/// E-I06-1: a looping GIF of 15 pictures a second that was made smaller is not larger than the full one, and the image host
/// gets it: a GIF is a picture (`FileHelpers.ImageFileExtensions`).
/// Covers: [F-RL-EX-03][F-RL-EX-06]
#[test]
fn a_small_gif_is_uploaded() {
    run_test(&WHOLE, &playing_options(), "studio_recording", "gif", |s| {
        when_idle(&mut s.client)?;
        s.server.reply(
            IMG_ROUTE,
            MockReply {
                body: br#"{"link":"https://i.example.test/w.gif"}"#.to_vec(),
                ..MockReply::default()
            },
        );
        set(
            s,
            &[
                ("DefaultTaskSettings.AfterCaptureJob", json!("UploadImageToHost")),
                (
                    "DefaultTaskSettings.ImageDestination",
                    json!("CustomImageUploader"),
                ),
            ],
        )?;
        let video = s.personal_folder.join("e2e-input/loop.mkv");
        std::fs::create_dir_all(video.parent().unwrap()).unwrap();
        std::fs::copy(repository("fixtures/studio/screen-720p30-10s.mkv"), &video).unwrap();
        trigger_job(&mut s.client, "studio.open", json!({ "path": video }))?;
        wait_for(Duration::from_secs(20), "the first picture", || {
            // Another test of this app may have left its changes
            let _ = task_support::discard_changes(s);
            let ready = editor(s).ok()?["previewMs"] == 0;
            (ready && label(s, "studio", "s-stu-name")?.contains("loop")).then_some(())
        })?;
        // Two seconds are enough
        let keep = json!({ "op": "trimClip", "at": 2000, "edge": "end" });
        trigger_job(&mut s.client, "studio.edit", keep)?;
        // The same GIF twice: as it is, then smaller and sent away
        let mut sizes = Vec::new();
        // The full one first
        for (optimize, tasks, name) in [(false, false, "loop.gif"), (true, true, "loop (2).gif")] {
            // 15 pictures a second for ever are the choices nobody made
            let prefs = ExportPrefs {
                format: ExportFormat::Gif,
                gif_optimize: optimize,
                run_tasks: tasks,
                ..ExportPrefs::default()
            };
            trigger_job(&mut s.client, "studio.export", json!({ "prefs": prefs }))?;
            let file = video.with_file_name(name);
            wait_for(Duration::from_secs(90), name, || {
                (editor(s).ok()?["export"] == "done" && file.is_file()).then_some(())
            })?;
            sizes.push(std::fs::read(file).unwrap());
        }
        let small = sizes.pop().unwrap();
        assert!(
            small.len() <= sizes[0].len(),
            "{} > {}",
            small.len(),
            sizes[0].len()
        );
        // The block that repeats a GIF, with 0 for ever
        let endless = [b"NETSCAPE2.0".as_slice(), &[3, 1, 0, 0, 0]].concat();
        assert!(
            small.windows(endless.len()).any(|part| part == endless),
            "it does not loop"
        );
        let head = [0x21, 0xf9, 0x04];
        let parts = small.windows(6).filter(|part| part.starts_with(&head));
        let delays: Vec<u16> = parts.map(|part| u16::from_le_bytes([part[4], part[5]])).collect();
        let total: u32 = delays.iter().map(|delay| u32::from(*delay)).sum();
        // 15 a second are 6 or 7 hundredths each, and the whole lasts two seconds
        assert!(
            delays.contains(&7) && (190..=210).contains(&total),
            "{total}: {delays:?}"
        );
        let route = IMG_ROUTE.trim_start_matches("POST ");
        let sent = wait_for(Duration::from_secs(20), "the upload", || {
            s.server
                .received()
                .into_iter()
                .find(|request| request.url.starts_with(route))
        })?;
        assert!(
            sent.body.windows(small.len()).any(|part| part == small),
            "another file was sent"
        );
        assert!(String::from_utf8_lossy(&sent.body).contains("filename=\"loop (2).gif\""));
        Ok(())
    })
    .unwrap();
}

/// E-I04-1: the app is killed 5 s into a recording. FFmpeg ends by itself, the next start
/// offers the session, and Open shows it with its pointer marks. Covers: [F-RL-REC-13]
#[test]
#[cfg(unix)]
fn a_killed_recording_is_offered_and_opens() {
    let mut first = Session::start(&playing_options()).unwrap();
    let folder = first.personal_folder.clone();
    let killed = (|| -> Result<(), String> {
        when_idle(&mut first.client)?;
        press(&mut first)?;
        pick_source(&mut first, pick_area)?;
        press_pill(&mut first, "record")?;
        wait_recording(&mut first)?;
        std::thread::sleep(Duration::from_millis(1500));
        assert!(press_accelerator(&mut first.client, MARK_KEY)?);
        std::thread::sleep(Duration::from_millis(3500));
        Ok(())
    })();
    let kill = |args: &[&str]| {
        std::process::Command::new(args[0])
            .args(&args[1..])
            .status()
            .unwrap()
    };
    kill(&["kill", "-9", &first.pid().to_string()]);
    // Nothing records the screen after the app is gone; only the encoder of this folder is looked at
    let own = format!("{}/.*part[0-9]+", folder.file_name().unwrap().to_string_lossy());
    let ended = wait_for(Duration::from_secs(10), "the end of FFmpeg", || {
        (!kill(&["pgrep", "-f", &own]).success()).then_some(())
    });
    // One that is left would go on after the test
    kill(&["pkill", "-9", "-f", &own]);
    killed.unwrap();
    ended.unwrap();
    assert_eq!(
        first.wait_exit(Duration::from_secs(5)),
        None,
        "it ended by itself"
    );
    // The next start finds the files of the one before
    let mut options = playing_options();
    // Its folders are those of the first app
    for (name, path) in [
        ("SHAREX_PERSONAL_FOLDER", folder.clone()),
        ("SHAREX_DOCUMENTS_FOLDER", folder.join("Documents")),
    ] {
        options
            .env
            .push((name.to_owned(), path.to_string_lossy().into_owned()));
    }
    // It finds a session that never ended
    let mut second = Session::start(&options).unwrap();
    let opened = (|| -> Result<(), String> {
        wait_for(Duration::from_secs(20), "the offer", || {
            label(&mut second, "dialog", "s-com-05-opt-0")
        })?;
        let open = json!({ "viewport": "dialog", "id": "s-com-05-opt-0" });
        second.client.call("ui.clickId", open)?;
        let state = wait_for(Duration::from_secs(30), "the first picture", || {
            editor(&mut second).ok().filter(|state| state["previewMs"] == 0)
        })?;
        assert!(state["durationMs"].as_u64() >= Some(4000), "{state}");
        // The mark is in the telemetry that was on the disk
        trigger_job(&mut second.client, "studio.edit", json!({ "op": "suggestZooms" }))?;
        assert_eq!(blocks(&mut second, "zoom").len(), 1);
        Ok(())
    })();
    second.close();
    first.close();
    opened.unwrap();
}
