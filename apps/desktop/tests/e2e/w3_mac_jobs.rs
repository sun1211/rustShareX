//! Every job on macOS (plan B-20, card R5-17; `$TS` `w3-mac-jobs.test.ts`, DR-44 / MAC-39): each job is triggered on the
//! built app the way a hotkey press would (`jobs.run`, with the task settings of a workflow) and must show an observable
//! effect: a window opens, a task saves or uploads a file, a recording starts, a state toggles, or a documented message
//! explains why nothing could be done.
//!
//! **One app per job.** `$TS` shares one session and its reset closes every tool window. `app.reset` of the Rust app
//! leaves tool windows open, so a shared app would let the window an earlier job opened pass for the next job's. Each
//! test therefore starts its own app (a launch takes about half a second) with the one-display fixture as its screen,
//! the fake window list, the fake FFmpeg and a mock upload host.
//!
//! **What differs from `$TS`** (the Rust app's own UI, the observable effect is the same job doing its work):
//! the three upload windows are `clipboard-upload`, `text-upload` and `url-upload` (not one `dialog`); the recorder
//! jobs show the recorder bar and the engine's `running` state (there is no recorder tray); the file and folder
//! uploads take their file from the shell's dialog, so the run carries `file` as the main window and the CLI hand it
//! over. `NOT_PORTED` lists the jobs that have no such check and why; `the_table_covers_every_job_but_none` keeps the
//! two lists equal to the 82 jobs.
#![cfg(feature = "e2e")]
#![cfg(target_os = "macos")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use sx_contracts::jobs::JobKind;
use sx_e2e_client::failure::save_failure;
use sx_e2e_client::harness::{screenshot_files, trigger_job, wait_for, when_idle};
use sx_e2e_client::history_fixture::{FixtureFolder, make_fixture_folder, solid_png};
use sx_e2e_client::main_window::patch_application;
use sx_e2e_client::mock_http::MockReply;
use sx_e2e_client::pipeline::{accelerators_of, read_clipboard, shell_log};
use sx_e2e_client::screens::texts_in;
use sx_e2e_client::session::{Session, SessionOptions};

/// One window the fake inspector reports as active, so the window jobs have a target.
const FAKE_WINDOWS: &str = r#"{"windows":[
  {"id":"101","title":"Notes - Editor","processName":"notes","bounds":{"x":20,"y":30,"width":200,"height":120}}],
  "active":"101"}"#;

/// The task list the shell and the tests read.
const TASK_LIST: &str = "sx_contracts::shared::task_list::TaskList";

/// The state of the recorder.
const RECORDING: &str = "sx_feature_recording::commands::RecordingState";

/// The state of the capture flow.
const CAPTURE: &str = "sx_feature_capture::state::CaptureState";

/// The fake FFmpeg built by `cargo xtask fixtures build-fake-ffmpeg`.
fn fake_ffmpeg() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/fake-ffmpeg/ffmpeg")
        .canonicalize()
        .expect("run `cargo xtask fixtures build-fake-ffmpeg` first")
}

/// A display-layout fixture folder of the repository.
fn display_fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/display-layouts")
        .join(name)
        .canonicalize()
        .expect("the fixture folder exists")
}

/// The custom uploader that posts any kind of file to the (rewritten) host.
fn uploaders_document() -> String {
    let list = json!([{
        "Version": "17.0.0", "Name": "e2e", "DestinationType": "ImageUploader, TextUploader, FileUploader",
        "RequestMethod": "POST", "RequestURL": "https://uploads.example.test/upload",
        "Body": "MultipartFormData", "FileFormName": "file", "URL": "{json:link}"
    }]);
    json!({
        "CustomUploadersList": list,
        "CustomImageUploaderSelected": 0, "CustomTextUploaderSelected": 0, "CustomFileUploaderSelected": 0
    })
    .to_string()
}

/// The app of every job: the one-display screen, the fake window list, the custom uploader and the provider mock.
fn options() -> SessionOptions {
    options_with(&display_fixture("single"), FAKE_WINDOWS)
}

/// The app of a job over the screen of the layout folder `screen` and the fake window list `windows` (JSON).
fn options_with(screen: &Path, windows: &str) -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        env: vec![
            (
                "SHAREX_E2E_FAKE_CAPTURE".to_owned(),
                screen.to_string_lossy().into_owned(),
            ),
            ("SHAREX_E2E_FAKE_WINDOWS".to_owned(), windows.to_owned()),
        ],
        seed: vec![("UploadersConfig.json".to_owned(), uploaders_document())],
        mock_providers: true,
        ..SessionOptions::default()
    }
}

/// The task settings of the workflow that runs the job: captures are saved only, recordings use the fake FFmpeg over a
/// custom region and never ask before an abort.
fn task_settings() -> Value {
    json!({
        "UseDefaultAfterCaptureJob": false, "AfterCaptureJob": "SaveImageToFile",
        "UseDefaultCaptureSettings": false,
        "CaptureSettings": {
            "CaptureCustomRegion": { "X": 20, "Y": 20, "Width": 200, "Height": 100 },
            "ScreenRecordAskConfirmationOnAbort": false,
            "FFmpegOptions": { "OverrideCLIPath": true, "CLIPath": fake_ffmpeg().to_string_lossy() }
        }
    })
}

/// What a job may need on disk: a picture and a folder with one file, in a folder removed when the test ends.
struct Fixture {
    /// The folder that holds everything (removed on drop).
    _folder: FixtureFolder,
    /// A PNG picture.
    picture: PathBuf,
    /// A folder with one file in it.
    files: PathBuf,
}

/// Makes the fixture of one test.
fn fixture() -> Fixture {
    // A fresh folder per test, so nothing one job writes reaches the next
    let folder = make_fixture_folder("mac-jobs").expect("a fixture folder");
    let files = folder.folder.join("files");
    std::fs::create_dir_all(&files).expect("the folder of files");
    let png = solid_png(40, 30, [10, 200, 30, 255]).expect("a picture");
    let picture = folder.folder.join("picture.png");
    std::fs::write(&picture, &png).expect("the picture");
    std::fs::write(files.join("picture.png"), &png).expect("the file in the folder");
    Fixture {
        _folder: folder,
        picture,
        files,
    }
}

/// Runs one job's check in a fresh app and leaves the evidence of a failure behind.
fn in_fresh_app(test: &str, check: impl FnOnce(&mut Session, &Fixture) -> Result<(), String>) {
    in_app(test, options(), check);
}

/// [`in_fresh_app`] over the app that `options` describe (another screen or window list).
fn in_app(
    test: &str,
    options: SessionOptions,
    check: impl FnOnce(&mut Session, &Fixture) -> Result<(), String>,
) {
    let fixture = fixture();
    let mut session = Session::start(&options).expect("the app starts");
    // Settled: the start-up commands (capability table, settings, hotkeys) are done
    when_idle(&mut session.client).expect("the app is idle");
    let outcome = catch_unwind(AssertUnwindSafe(|| check(&mut session, &fixture)));
    // A failed or panicking check leaves its evidence, as `run_test` does
    if !matches!(outcome, Ok(Ok(()))) {
        let root = Path::new(
            &std::env::var_os("SHAREX_E2E_FAILURES").unwrap_or_else(|| "target/e2e/failures".into()),
        )
        .to_path_buf();
        let _ = save_failure(&root, "w3_mac_jobs", test, &mut session);
    }
    // A panic goes on to fail the test with its own message
    match outcome {
        Ok(result) => result.unwrap(),
        Err(panic) => resume_unwind(panic),
    }
}

/// Triggers `job` as a hotkey would (`jobs.run` with the workflow's task settings, and the file a shell hands over) and
/// returns the answer of the jobs feature, which must be a dispatch.
fn fire(s: &mut Session, job: &str, file: Option<&Path>) -> Result<Value, String> {
    let mut params = json!({ "job": job, "taskSettings": task_settings() });
    // A job that works on a file gets it the way the main window and the command line pass it
    if let Some(file) = file {
        params["file"] = json!(file.to_string_lossy());
    }
    let answer = trigger_job(&mut s.client, "jobs.run", params)?;
    // A refused or unhandled job has no effect to look for
    if answer["status"] != "dispatched" {
        return Err(format!("{job} was not dispatched: {answer}"));
    }
    Ok(answer)
}

/// Queues the answer of the next file, folder or colour dialog.
fn answer(s: &mut Session, kind: &str, path: &Path) -> Result<(), String> {
    s.client
        .call(
            "platform.fake.dialogs.answer",
            json!({ "kind": kind, "path": path.to_string_lossy() }),
        )
        .map(|_| ())
}

/// A slice of `state.inspect`.
fn slice(s: &mut Session, key: &str) -> Value {
    let state = s.client.call("state.inspect", json!({})).unwrap_or_default();
    state["slices"][key].clone()
}

/// The rows of the task list.
fn tasks(s: &mut Session) -> Vec<Value> {
    slice(s, TASK_LIST)["rows"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

/// A task row in the given phase, once there is one.
fn task_in(s: &mut Session, phase: &str) -> Option<Value> {
    tasks(s).into_iter().find(|t| t["phase"] == phase)
}

/// Whether the window of `kind` has drawn: its viewport has a tree with nodes.
fn drawn(s: &mut Session, kind: &str) -> bool {
    s.client
        .inspect(kind)
        .ok()
        .and_then(|tree| tree["nodes"].as_array().map(|nodes| !nodes.is_empty()))
        .unwrap_or(false)
}

/// Waits until the window of `kind` has drawn.
fn wait_window(s: &mut Session, kind: &str) -> Result<(), String> {
    wait_for(Duration::from_secs(20), &format!("the {kind} window"), || {
        drawn(s, kind).then_some(())
    })
}

/// A job that opens a window of its own.
fn window(s: &mut Session, job: &str, kind: &str) -> Result<(), String> {
    fire(s, job, None)?;
    wait_window(s, kind)
}

/// A job that asks for a file first: the dialog answers with the fixture picture, then the window of `kind` opens.
fn window_on_picture(s: &mut Session, f: &Fixture, job: &str, kind: &str) -> Result<(), String> {
    answer(s, "open", &f.picture)?;
    window(s, job, kind)
}

/// A job that ends in a completed task and a saved capture.
fn capture_saved(s: &mut Session, job: &str) -> Result<(), String> {
    fire(s, job, None)?;
    // The job's task reaches Completed with a file name
    let task = wait_for(Duration::from_secs(30), &format!("the {job} task"), || {
        task_in(s, "completed")
    })?;
    assert!(
        task["name"].as_str().is_some_and(|n| n.ends_with(".png")),
        "{task}"
    );
    // And the picture is on disk
    assert_eq!(screenshot_files(&s.personal_folder).len(), 1);
    Ok(())
}

/// The overlay's state line (its root node `s-cap-01`), once the overlay of display 1 is drawn.
fn overlay_state(s: &mut Session) -> Option<String> {
    let tree = s.client.inspect("region-overlay-1").ok()?;
    tree["nodes"]
        .as_array()?
        .iter()
        .find(|n| n["id"].as_str() == Some("s-cap-01"))
        .and_then(|n| n["value"].as_str().map(str::to_owned))
}

/// A job that opens the interactive region overlay: the overlay shows, Escape cancels it and no capture task starts.
fn overlay_cancelled(s: &mut Session, job: &str) -> Result<(), String> {
    fire(s, job, None)?;
    // 1. The overlay of the (fake) display appears
    wait_for(Duration::from_secs(15), "the overlay", || overlay_state(s))?;
    // 2. Its keys are ignored for the first 500 ms
    std::thread::sleep(Duration::from_millis(700));
    s.client.call(
        "ui.key",
        json!({ "key": "Escape", "viewport": "region-overlay-1" }),
    )?;
    // 3. Escape closes it and nothing is captured
    wait_for(Duration::from_secs(10), "the overlay gone", || {
        overlay_state(s).is_none().then_some(())
    })?;
    assert!(tasks(s).is_empty(), "a task started: {:?}", tasks(s));
    assert_eq!(slice(s, CAPTURE)["inFlight"], 0);
    Ok(())
}

/// A recorder job that first asks for a region: the overlay shows, Escape cancels it and no recording starts.
///
/// The bar that waited for the region stays on screen reading `Waiting...` after the cancel (the Rust recorder never
/// closes it); that is a finding of the port, not part of this check.
fn recorder_overlay_cancelled(s: &mut Session, job: &str) -> Result<(), String> {
    overlay_cancelled(s, job)?;
    // The recorder answers "not started" and records nothing
    wait_for(Duration::from_secs(10), "the recorder idle", || {
        let state = slice(s, RECORDING);
        (state["running"] == false && state["notStarted"] == 1).then_some(())
    })?;
    assert!(media_files(&s.personal_folder).is_empty());
    Ok(())
}

/// The label of the recorder bar's state (`Recording`, `Paused`), once the bar is drawn.
fn bar_state(s: &mut Session) -> Option<String> {
    let tree = s.client.inspect("recorder-bar").ok()?;
    let nodes = tree["nodes"].as_array()?;
    let state = nodes.iter().find(|n| n["id"].as_str() == Some("rec-state"))?;
    state["label"]
        .as_str()
        .or_else(|| state["value"].as_str())
        .map(str::to_owned)
}

/// Waits until the recorder bar reads `text`.
fn wait_bar(s: &mut Session, text: &str) -> Result<(), String> {
    wait_for(
        Duration::from_secs(20),
        &format!("the bar reading {text}"),
        || bar_state(s).filter(|t| t == text).map(|_| ()),
    )
}

/// A job that starts a recording straight away: the engine records and the bar reads `Recording`.
fn recording_starts(s: &mut Session, job: &str) -> Result<(), String> {
    fire(s, job, None)?;
    wait_bar(s, "Recording")?;
    assert_eq!(slice(s, RECORDING)["running"], true);
    Ok(())
}

/// The finished recordings below the personal folder.
fn media_files(personal: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![personal.to_path_buf()];
    // Walk every folder; the final media files are collected, not the `.partN` segments
    while let Some(folder) = pending.pop() {
        // An unreadable folder is skipped
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        // Each entry is a folder to walk later or a file to judge
        for entry in entries.flatten() {
            let path = entry.path();
            // A sub-folder is walked later
            if path.is_dir() {
                pending.push(path);
                continue;
            }
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            // Only whole recordings count
            if !name.contains(".part")
                && [".mp4", ".gif", ".webm", ".mkv"]
                    .iter()
                    .any(|e| name.ends_with(e))
            {
                found.push(path);
            }
        }
    }
    found
}

/// Configures the upload step to send every kind of data to the custom uploader of the seeded document.
fn upload_to_mock(s: &mut Session) -> Result<(), String> {
    trigger_job(
        &mut s.client,
        "tasks.configure_upload",
        json!({
            "imageDestination": "CustomImageUploader",
            "textDestination": "CustomTextUploader",
            "fileDestination": "CustomFileUploader",
        }),
    )
    .map(|_| ())
}

/// The mock host answers every upload with a link.
fn mock_answers(s: &Session) {
    s.server.reply(
        "POST /__host/uploads.example.test/upload",
        MockReply {
            body: br#"{"link":"https://cdn.example.test/shot.png"}"#.to_vec(),
            ..MockReply::default()
        },
    );
}

/// A job whose upload task completes against the mock host.
fn upload_completes(s: &mut Session, job: &str, file: Option<&Path>) -> Result<(), String> {
    // 1. The host answers with a link and the upload step sends to it
    mock_answers(s);
    upload_to_mock(s)?;
    // 2. The job's upload task reaches Completed
    fire(s, job, file)?;
    wait_for(Duration::from_secs(30), &format!("the {job} upload"), || {
        task_in(s, "completed")
    })?;
    // 3. The host received exactly one upload
    let posts = s
        .server
        .received()
        .into_iter()
        .filter(|r| r.method == "POST")
        .count();
    assert_eq!(posts, 1, "one upload expected");
    Ok(())
}

/// The state of the OCR feature (`started` and `refused` counts).
const OCR: &str = "sx_feature_tools_data::ocr::feature::OcrState";

/// Drags a region over the overlay of display 1 once it accepts input (its first 500 ms are ignored).
fn drag_region(s: &mut Session, from: (f64, f64), to: (f64, f64)) -> Result<(), String> {
    // The overlay ignores keys and clicks for 500 ms after it appears
    std::thread::sleep(Duration::from_millis(700));
    s.client
        .call(
            "ui.drag",
            json!({
                "from": { "x": from.0, "y": from.1 }, "to": { "x": to.0, "y": to.1 },
                "viewport": "region-overlay-1",
            }),
        )
        .map(|_| ())
}

/// Waits until the overlay of display 1 is gone.
fn wait_overlay_gone(s: &mut Session) -> Result<(), String> {
    wait_for(Duration::from_secs(10), "the overlay gone", || {
        overlay_state(s).is_none().then_some(())
    })
}

/// The node `id` of the window `viewport` right now, `None` while the window or the node is not drawn.
fn node_in(s: &mut Session, viewport: &str, id: &str) -> Option<Value> {
    let tree = s.client.inspect(viewport).ok()?;
    tree["nodes"]
        .as_array()?
        .iter()
        .find(|n| n["id"].as_str() == Some(id))
        .cloned()
}

/// The text (value, else label) of the node `id` of the window `viewport`, `None` while it is not drawn.
fn text_in(s: &mut Session, viewport: &str, id: &str) -> Option<String> {
    let node = node_in(s, viewport, id)?;
    Some(
        node["value"]
            .as_str()
            .or_else(|| node["label"].as_str())
            .unwrap_or_default()
            .to_owned(),
    )
}

/// The OCR region job (R-03): the overlay asks for a region while no OCR window exists, and the picked region opens the OCR
/// window with its picture (`$TS` flow 04: "region selection -> OCR").
fn ocr_region_picked(s: &mut Session, job: &str) -> Result<(), String> {
    fire(s, job, None)?;
    // 1. The overlay shows and the OCR window waits for the answer: it is not there yet
    wait_for(Duration::from_secs(15), "the overlay", || overlay_state(s))?;
    assert!(
        !drawn(s, "ocr"),
        "the OCR window opened before the user chose a region"
    );
    // 2. The user drags 100 x 60 at (20, 20): the overlay closes and the OCR window opens on a picture
    drag_region(s, (20.0, 20.0), (120.0, 80.0))?;
    wait_window(s, "ocr")?;
    wait_overlay_gone(s)?;
    assert!(
        node_in(s, "ocr", "s-ocr-picture").is_some(),
        "the OCR window shows no picture frame"
    );
    // 3. One job was counted and none was refused (a refusal is the error toast)
    let state = slice(s, OCR);
    assert_eq!(
        (state["started"].clone(), state["refused"].clone()),
        (json!(1), json!(0)),
        "{state}"
    );
    Ok(())
}

/// The runs the fake FFmpeg logged in the personal folder, one argv per run.
fn ffmpeg_runs(personal: &Path) -> Vec<Vec<String>> {
    let text = std::fs::read_to_string(personal.join("fake-ffmpeg.log")).unwrap_or_default();
    // One JSON array per line; a line that is not one is skipped
    text.lines()
        .filter_map(|l| serde_json::from_str::<Vec<String>>(l).ok())
        .collect()
}

/// A recorder job on the active window (R-08): the recording starts and FFmpeg crops the window's rectangle. The fake window
/// list holds one active window, 200 x 120 at (20, 30); macOS grabs the screen and crops it (`$TS` flow 11 section 2:
/// "Active window -> window rectangle").
fn active_window_recording(s: &mut Session, job: &str) -> Result<(), String> {
    recording_starts(s, job)?;
    // The first run that reads an input is the recording (the probe and the device listing are runs too)
    let first = ffmpeg_runs(&s.personal_folder)
        .into_iter()
        .find(|argv| argv.iter().any(|a| a == "-i") && !argv.iter().any(|a| a == "-list_devices"))
        .unwrap_or_default()
        .join(" ");
    assert!(first.contains("crop=200:120:20:30"), "argv: {first}");
    Ok(())
}

/// The jobs with a test in this file, and one test per job. Every job runs in its own app.
macro_rules! ported {
    ($($test:ident: $job:literal => $check:expr;)+) => {
        /// The jobs that have a test below.
        const PORTED: &[&str] = &[$($job),+];
        $(
            /// Covers: [MAC-39] the job has an observable effect on macOS
            #[test]
            fn $test() {
                in_fresh_app(stringify!($test), |s, f| ($check)(s, f, $job));
            }
        )+
    };
}

ported! {
    // Upload
    file_upload: "FileUpload" => |s: &mut Session, f: &Fixture, job| upload_completes(s, job, Some(&f.picture));
    folder_upload: "FolderUpload" => |s: &mut Session, f: &Fixture, job| upload_completes(s, job, Some(&f.files));
    clipboard_upload: "ClipboardUpload" => |s: &mut Session, _f: &Fixture, job| {
        // The clipboard holds the text the job uploads
        s.client.call("platform.fake.clipboard.write", json!({ "text": "mac jobs clipboard text" }))?;
        upload_completes(s, job, None)
    };
    clipboard_upload_with_content_viewer: "ClipboardUploadWithContentViewer" => |s: &mut Session, _f: &Fixture, job| window(s, job, "clipboard-upload");
    upload_text: "UploadText" => |s: &mut Session, _f: &Fixture, job| window(s, job, "text-upload");
    upload_url: "UploadURL" => |s: &mut Session, _f: &Fixture, job| window(s, job, "url-upload");
    drag_drop_upload: "DragDropUpload" => |s: &mut Session, _f: &Fixture, job| window(s, job, "drop");
    shorten_url: "ShortenURL" => |s: &mut Session, _f: &Fixture, job| window(s, job, "url-upload");
    stop_uploads: "StopUploads" => |s: &mut Session, f: &Fixture, job| {
        // 1. The host holds the upload for 15 s, so the task stays running
        s.server.reply(
            "POST /__host/uploads.example.test/upload",
            MockReply {
                delay: Some(Duration::from_secs(15)),
                body: br#"{"link":"https://cdn.example.test/slow.png"}"#.to_vec(),
                ..MockReply::default()
            },
        );
        upload_to_mock(s)?;
        fire(s, "FileUpload", Some(&f.picture))?;
        wait_for(Duration::from_secs(15), "the upload running", || task_in(s, "running"))?;
        // 2. Stop every task: the stop must land while the request is still in flight, so it ends the task well before
        // the host would have answered (not when the request returns)
        let stopped_at = std::time::Instant::now();
        fire(s, job, None)?;
        wait_for(Duration::from_secs(15), "the upload stopped", || task_in(s, "cancelled"))?;
        let latency = stopped_at.elapsed();
        // The measured latency goes into the log of the run (`--nocapture`)
        eprintln!("StopUploads: the upload ended {latency:?} after the stop");
        assert!(
            latency < Duration::from_secs(5),
            "the stop took {latency:?}: it waited for the request in flight"
        );
        // The task ended cancelled, never completed
        assert!(task_in(s, "completed").is_none(), "a stopped upload completed: {:?}", tasks(s));
        Ok(())
    };
    // Capture
    print_screen: "PrintScreen" => |s: &mut Session, _f: &Fixture, job| capture_saved(s, job);
    active_monitor: "ActiveMonitor" => |s: &mut Session, _f: &Fixture, job| capture_saved(s, job);
    rectangle_region: "RectangleRegion" => |s: &mut Session, _f: &Fixture, job| overlay_cancelled(s, job);
    custom_region: "CustomRegion" => |s: &mut Session, _f: &Fixture, job| capture_saved(s, job);
    last_region: "LastRegion" => |s: &mut Session, _f: &Fixture, job| overlay_cancelled(s, job);
    scrolling_capture: "ScrollingCapture" => |s: &mut Session, _f: &Fixture, job| window(s, job, "scrolling-capture");
    auto_capture: "AutoCapture" => |s: &mut Session, _f: &Fixture, job| window(s, job, "auto-capture");
    start_auto_capture: "StartAutoCapture" => |s: &mut Session, _f: &Fixture, job| {
        // Auto capture repeats every second, does not wait for uploads and does not minimise the app, so the shot is
        // observable (`$TS` `autoCaptureRepeatTime: 1, autoCaptureMinimizeToTray: false, autoCaptureWaitUpload: false`)
        trigger_job(
            &mut s.client,
            "auto_capture.configure",
            json!({ "repeatTime": 1, "minimizeToTray": false, "waitUpload": false }),
        )?;
        fire(s, job, None)?;
        // The first shot comes after the first interval
        wait_for(Duration::from_secs(20), "an auto capture shot", || task_in(s, "completed"))?;
        fire(s, "StopAutoCapture", None)?;
        Ok(())
    };
    stop_auto_capture: "StopAutoCapture" => |s: &mut Session, _f: &Fixture, job| {
        // One second between shots, as in `$TS`: with the 60 s default a missed stop would show no shot in the 4.5 s the
        // check waits, and the check could never fail
        trigger_job(
            &mut s.client,
            "auto_capture.configure",
            json!({ "repeatTime": 1, "minimizeToTray": false, "waitUpload": false }),
        )?;
        fire(s, "StartAutoCapture", None)?;
        wait_for(Duration::from_secs(20), "an auto capture shot", || task_in(s, "completed"))?;
        // 1. Stop, then let any shot already under way finish
        fire(s, job, None)?;
        std::thread::sleep(Duration::from_millis(1500));
        let stopped = tasks(s).len();
        // 2. Three more intervals without a new shot
        std::thread::sleep(Duration::from_secs(3));
        assert_eq!(tasks(s).len(), stopped, "a shot was taken after the stop");
        Ok(())
    };
    // Recording
    screen_recorder: "ScreenRecorder" => |s: &mut Session, _f: &Fixture, job| recorder_overlay_cancelled(s, job);
    screen_recorder_custom_region: "ScreenRecorderCustomRegion" => |s: &mut Session, _f: &Fixture, job| recording_starts(s, job);
    screen_recorder_active_window: "ScreenRecorderActiveWindow" => |s: &mut Session, _f: &Fixture, job| active_window_recording(s, job);
    screen_recorder_gif: "ScreenRecorderGIF" => |s: &mut Session, _f: &Fixture, job| recorder_overlay_cancelled(s, job);
    screen_recorder_gif_active_window: "ScreenRecorderGIFActiveWindow" => |s: &mut Session, _f: &Fixture, job| active_window_recording(s, job);
    screen_recorder_gif_custom_region: "ScreenRecorderGIFCustomRegion" => |s: &mut Session, _f: &Fixture, job| recording_starts(s, job);
    stop_screen_recording: "StopScreenRecording" => |s: &mut Session, _f: &Fixture, job| {
        recording_starts(s, "ScreenRecorderCustomRegion")?;
        fire(s, job, None)?;
        // The bar goes and the video file is written by the (fake) FFmpeg
        wait_for(Duration::from_secs(20), "the bar gone", || bar_state(s).is_none().then_some(()))?;
        let personal = s.personal_folder.clone();
        wait_for(Duration::from_secs(20), "the video file", || {
            Some(media_files(&personal)).filter(|f| !f.is_empty())
        })?;
        Ok(())
    };
    pause_screen_recording: "PauseScreenRecording" => |s: &mut Session, _f: &Fixture, job| {
        recording_starts(s, "ScreenRecorderCustomRegion")?;
        // 1. Pause
        fire(s, job, None)?;
        wait_bar(s, "Paused")?;
        // 2. The same job resumes
        fire(s, job, None)?;
        wait_bar(s, "Recording")?;
        Ok(())
    };
    abort_screen_recording: "AbortScreenRecording" => |s: &mut Session, _f: &Fixture, job| {
        recording_starts(s, "ScreenRecorderCustomRegion")?;
        fire(s, job, None)?;
        // The bar goes and nothing is saved
        wait_for(Duration::from_secs(20), "the bar gone", || bar_state(s).is_none().then_some(()))?;
        std::thread::sleep(Duration::from_millis(1500));
        assert!(media_files(&s.personal_folder).is_empty(), "{:?}", media_files(&s.personal_folder));
        assert_eq!(slice(s, RECORDING)["aborted"], 1);
        Ok(())
    };
    // The app shell (R-21): the window and the process
    open_main_window: "OpenMainWindow" => |s: &mut Session, _f: &Fixture, job| {
        // 1. The main window hides to the tray, as closing it does (the hint toast is off: it would open a window)
        patch_application(&mut s.client, &json!({ "ShowTray": true, "FirstTimeMinimizeToTray": false }))?;
        s.client.call("window.close", json!({}))?;
        wait_for(Duration::from_secs(10), "the main window to hide", || {
            (s.client.call("window.state", json!({})).ok()?["visible"] == false).then_some(())
        })?;
        // 2. The job shows it again
        fire(s, job, None)?;
        wait_for(Duration::from_secs(10), "the main window to show", || {
            (s.client.call("window.state", json!({})).ok()?["visible"] == true).then_some(())
        })
    };
    toggle_actions_toolbar: "ToggleActionsToolbar" => |s: &mut Session, _f: &Fixture, job| {
        // 1. The job opens the strip (the control channel names its viewport `actions-toolbar`)
        fire(s, job, None)?;
        wait_window(s, "actions-toolbar")?;
        // 2. The same job closes it again
        fire(s, job, None)?;
        wait_for(Duration::from_secs(10), "the strip to close", || {
            (!drawn(s, "actions-toolbar")).then_some(())
        })
    };
    exit_sharex: "ExitShareX" => |s: &mut Session, _f: &Fixture, job| {
        // Nothing records: the job ends the app, and it ends cleanly
        fire(s, job, None)?;
        match s.wait_exit(Duration::from_secs(20)) {
            Some(0) => Ok(()),
            other => Err(format!("the app did not exit with code 0: {other:?}")),
        }
    };
    // Screen tools and pins
    color_picker: "ColorPicker" => |s: &mut Session, _f: &Fixture, job| window(s, job, "color-picker");
    screen_color_picker: "ScreenColorPicker" => |s: &mut Session, _f: &Fixture, job| window(s, job, "screen-color-picker");
    ruler: "Ruler" => |s: &mut Session, _f: &Fixture, job| window(s, job, "ruler");
    mouse_highlighter: "MouseHighlighter" => |s: &mut Session, _f: &Fixture, job| window(s, job, "mouse-highlighter");
    pin_to_screen: "PinToScreen" => |s: &mut Session, _f: &Fixture, job| window(s, job, "pin-startup");
    // The region overlay of the job shows and Escape cancels it; the drag that pins a region is `pin_to_screen_cases`
    pin_to_screen_from_screen: "PinToScreenFromScreen" => |s: &mut Session, _f: &Fixture, job| overlay_cancelled(s, job);
    pin_to_screen_from_clipboard: "PinToScreenFromClipboard" => |s: &mut Session, f: &Fixture, job| {
        // The clipboard holds a picture
        s.client.call("platform.fake.clipboard.write", json!({ "file": f.picture.to_string_lossy() }))?;
        assert!(read_clipboard(&mut s.client)?.has_image);
        window(s, job, "pin")
    };
    pin_to_screen_from_file: "PinToScreenFromFile" => |s: &mut Session, f: &Fixture, job| window_on_picture(s, f, job, "pin");
    pin_to_screen_close_all: "PinToScreenCloseAll" => |s: &mut Session, f: &Fixture, job| {
        // 1. A pin to close
        window_on_picture(s, f, "PinToScreenFromFile", "pin")?;
        let pins = |s: &mut Session| s.client.call("pin.probe", json!({})).map(|p| p["count"].as_u64().unwrap_or(0));
        wait_for(Duration::from_secs(10), "a pin", || (pins(s).ok()? == 1).then_some(()))?;
        // 2. The job closes every pin
        fire(s, job, None)?;
        wait_for(Duration::from_secs(10), "no pin", || (pins(s).ok()? == 0).then_some(()))?;
        Ok(())
    };
    // Image tools
    image_editor: "ImageEditor" => |s: &mut Session, f: &Fixture, job| window_on_picture(s, f, job, "editor");
    image_beautifier: "ImageBeautifier" => |s: &mut Session, f: &Fixture, job| window_on_picture(s, f, job, "editor");
    image_effects: "ImageEffects" => |s: &mut Session, f: &Fixture, job| window_on_picture(s, f, job, "image-effects");
    image_viewer: "ImageViewer" => |s: &mut Session, f: &Fixture, job| window_on_picture(s, f, job, "viewer");
    background_remover: "BackgroundRemover" => |s: &mut Session, _f: &Fixture, job| window(s, job, "background-remover");
    image_comparer: "ImageComparer" => |s: &mut Session, _f: &Fixture, job| window(s, job, "image-comparer");
    icon_converter: "IconConverter" => |s: &mut Session, _f: &Fixture, job| window(s, job, "icon-converter");
    image_combiner: "ImageCombiner" => |s: &mut Session, _f: &Fixture, job| window(s, job, "image-combiner");
    image_splitter: "ImageSplitter" => |s: &mut Session, _f: &Fixture, job| window(s, job, "image-splitter");
    image_resizer: "ImageResizer" => |s: &mut Session, _f: &Fixture, job| window(s, job, "image-resizer");
    image_converter: "ImageConverter" => |s: &mut Session, _f: &Fixture, job| window(s, job, "image-converter");
    image_watermark: "ImageWatermark" => |s: &mut Session, _f: &Fixture, job| window(s, job, "image-watermark");
    image_thumbnailer: "ImageThumbnailer" => |s: &mut Session, _f: &Fixture, job| window(s, job, "image-thumbnailer");
    // Video tools: the five jobs of plan gap G4 opened these windows from their handlers
    video_converter: "VideoConverter" => |s: &mut Session, _f: &Fixture, job| window(s, job, "video-converter");
    video_trimmer: "VideoTrimmer" => |s: &mut Session, _f: &Fixture, job| window(s, job, "video-trimmer");
    video_thumbnailer: "VideoThumbnailer" => |s: &mut Session, _f: &Fixture, job| window(s, job, "video-thumbnailer");
    animated_gif_trimmer: "AnimatedGifTrimmer" => |s: &mut Session, _f: &Fixture, job| window(s, job, "gif-trimmer");
    // Analyze, QR and data tools
    analyze_image: "AnalyzeImage" => |s: &mut Session, _f: &Fixture, job| window(s, job, "analyze-image");
    ocr: "OCR" => |s: &mut Session, _f: &Fixture, job| ocr_region_picked(s, job);
    qr_code: "QRCode" => |s: &mut Session, _f: &Fixture, job| window(s, job, "qr-code");
    qr_code_decode_from_screen: "QRCodeDecodeFromScreen" => |s: &mut Session, _f: &Fixture, job| window(s, job, "qr-code");
    qr_code_scan_region: "QRCodeScanRegion" => |s: &mut Session, _f: &Fixture, job| window(s, job, "qr-code");
    hash_check: "HashCheck" => |s: &mut Session, _f: &Fixture, job| window(s, job, "hash-checker");
    metadata: "Metadata" => |s: &mut Session, _f: &Fixture, job| window(s, job, "metadata-tool");
    index_folder: "IndexFolder" => |s: &mut Session, f: &Fixture, job| {
        // The folder dialog answers with the fixture folder; the index file task completes
        answer(s, "folder", &f.files)?;
        // The index is uploaded as text (original `UploadManager.IndexFolder`): the destinations go to the mock host, as
        // the `$TS` suite's `beforeAll` (`useMockUploader`) sets them for every check
        mock_answers(s);
        upload_to_mock(s)?;
        fire(s, job, None)?;
        wait_for(Duration::from_secs(30), "the index task", || task_in(s, "completed"))?;
        Ok(())
    };
    // Window tools
    clipboard_viewer: "ClipboardViewer" => |s: &mut Session, _f: &Fixture, job| window(s, job, "clipboard-viewer");
    borderless_window: "BorderlessWindow" => |s: &mut Session, _f: &Fixture, job| window(s, job, "borderless-window");
    inspect_window: "InspectWindow" => |s: &mut Session, _f: &Fixture, job| window(s, job, "inspect-window");
    network_monitor: "NetworkMonitor" => |s: &mut Session, _f: &Fixture, job| window(s, job, "network-monitor");
    monitor_test: "MonitorTest" => |s: &mut Session, _f: &Fixture, job| window(s, job, "monitor-test");
    // Hotkeys and the shell
    disable_hotkeys: "DisableHotkeys" => |s: &mut Session, _f: &Fixture, job| {
        // The defaults of macOS are registered with the OS (the fake)
        let before = accelerators_of(&mut s.client)?;
        assert!(!before.is_empty(), "no hotkeys are registered at start");
        // 1. Off: no accelerator stays registered, and the tip says so
        fire(s, job, None)?;
        wait_for(Duration::from_secs(10), "hotkeys off", || {
            accelerators_of(&mut s.client).ok().filter(|a| a.is_empty()).map(|_| ())
        })?;
        wait_for(Duration::from_secs(10), "the disabled tip", || {
            let toast = s.client.inspect("toast").ok()?;
            let texts = sx_e2e_client::screens::texts_in(&toast);
            texts.iter().any(|t| t == "Hotkeys disabled.").then_some(())
        })?;
        // 2. On again: the same accelerators are back
        fire(s, job, None)?;
        wait_for(Duration::from_secs(10), "hotkeys on", || {
            accelerators_of(&mut s.client).ok().filter(|a| *a == before).map(|_| ())
        })?;
        Ok(())
    };
    open_screenshots_folder: "OpenScreenshotsFolder" => |s: &mut Session, _f: &Fixture, job| {
        // 1. The shell is asked to open the screenshots folder: here the default one below the personal folder
        fire(s, job, None)?;
        let folder = s.personal_folder.join("Screenshots").to_string_lossy().into_owned();
        let calls = wait_for(Duration::from_secs(10), "folder opened", || {
            shell_log(&mut s.client).ok().filter(|calls| !calls.is_empty())
        })?;
        // The one call opens exactly that folder as a path
        assert_eq!(
            calls
                .iter()
                .map(|c| (c.kind.as_str(), c.target.as_str()))
                .collect::<Vec<_>>(),
            [("path", folder.as_str())]
        );
        Ok(())
    };
    open_history: "OpenHistory" => |s: &mut Session, _f: &Fixture, job| window(s, job, "history");
    open_image_history: "OpenImageHistory" => |s: &mut Session, _f: &Fixture, job| window(s, job, "image-history");
}

/// The jobs with no test in this file, each with the reason. Every one is a finding of the port, listed in
/// `E2E-REPORT.md` with the same words: either the Rust app does not do what `$TS` does yet, or a fake the check needs
/// does not exist.
const NOT_PORTED: &[(&str, &str)] = &[
    (
        "ActiveWindow",
        "the fake capture cannot capture a window: the capture ends with error.capture",
    ),
    (
        "CustomWindow",
        "the fake capture cannot capture a window: the capture ends with error.capture",
    ),
    (
        "StartScreenRecorder",
        "without a last region the recorder answers not started; $TS falls back to the custom region",
    ),
    (
        "StartScreenRecorderGIF",
        "without a last region the recorder answers not started; $TS falls back to the custom region",
    ),
    (
        "StudioRecording",
        "a job of the rebuild (X19) with its own suite: `studio_recording`",
    ),
    (
        "StripMetadata",
        "the result message has no toast yet (the data tools' silent-mode sink is empty)",
    ),
    (
        "ActiveWindowBorderless",
        "the fake window controller keeps no call log to read",
    ),
    (
        "ActiveWindowTopMost",
        "the fake window controller keeps no call log to read",
    ),
    (
        "ToggleTrayMenu",
        "it pops the real macOS menu up and blocks in the menu's own event loop until a person closes it; the job reaching the app is `wiring_shell_jobs`, the request on the icon is a `sx-platform` test",
    ),
];

/// Covers: [MAC-39] the table covers every job but none
#[test]
fn the_table_covers_every_job_but_none() {
    // Scenario: the job catalog is the source of truth for the 82 jobs
    let mut listed: Vec<&str> = PORTED
        .iter()
        .copied()
        .chain(NOT_PORTED.iter().map(|(job, _)| *job))
        .collect();
    let mut expected: Vec<&str> = JobKind::ALL
        .iter()
        .filter(|job| **job != JobKind::None)
        .map(|job| job.row().name)
        .collect();
    listed.sort_unstable();
    expected.sort_unstable();
    // A job in both lists, or in neither, shows up as a difference
    assert_eq!(listed, expected);
    assert_eq!(listed.len(), 82);
}

/// Covers: [MAC-39][F-T-10] R-03: the OCR region job leaves the app answering while the overlay waits for the user (the overlay
/// is drawn by the UI thread, so a pick that waited on it would freeze the control channel too); Escape ends the job quietly
/// and a second start works
#[test]
fn the_ocr_region_job_keeps_the_app_answering_until_the_user_decides() {
    in_fresh_app(
        "the_ocr_region_job_keeps_the_app_answering_until_the_user_decides",
        |s, _f| {
            fire(s, "OCR", None)?;
            wait_for(Duration::from_secs(15), "the overlay", || overlay_state(s))?;
            // 1. Two seconds without an answer: the control channel keeps answering, the overlay stays and no window opens
            let begin = Instant::now();
            let mut probes = 0;
            // One probe per 100 ms: `state.inspect` is answered by the frames of the UI thread
            while begin.elapsed() < Duration::from_secs(2) {
                let state = s.client.call("state.inspect", json!({}))?;
                assert!(
                    state["slices"].is_object(),
                    "state.inspect gave no slices: {state}"
                );
                assert!(
                    overlay_state(s).is_some(),
                    "the overlay went away before the user decided"
                );
                assert!(!drawn(s, "ocr"), "the OCR window opened before the user decided");
                probes += 1;
                std::thread::sleep(Duration::from_millis(100));
            }
            assert!(probes >= 10, "only {probes} probes were answered in two seconds");
            // 2. Escape cancels: the overlay goes, no OCR window opens and nothing was refused
            s.client.call(
                "ui.key",
                json!({ "key": "Escape", "viewport": "region-overlay-1" }),
            )?;
            wait_overlay_gone(s)?;
            assert!(!drawn(s, "ocr"), "a cancelled region opened the OCR window");
            let state = slice(s, OCR);
            assert_eq!(
                (state["started"].clone(), state["refused"].clone()),
                (json!(1), json!(0)),
                "{state}"
            );
            // 3. A second start works: the overlay shows again
            fire(s, "OCR", None)?;
            wait_for(Duration::from_secs(15), "the second overlay", || overlay_state(s))?;
            std::thread::sleep(Duration::from_millis(700));
            s.client.call(
                "ui.key",
                json!({ "key": "Escape", "viewport": "region-overlay-1" }),
            )?;
            wait_overlay_gone(s)?;
            assert!(!drawn(s, "ocr"));
            Ok(())
        },
    );
}

/// Covers: [MAC-39][F-REC-01] R-08: with no active window the recorder answers not started and writes no file
#[test]
fn a_recording_of_the_active_window_without_one_answers_not_started() {
    let options = options_with(&display_fixture("single"), r#"{"windows":[]}"#);
    in_app(
        "a_recording_of_the_active_window_without_one_answers_not_started",
        options,
        |s, _f| {
            fire(s, "ScreenRecorderActiveWindow", None)?;
            // The recorder says it did not start, and is not running
            wait_for(Duration::from_secs(15), "the recorder not started", || {
                let state = slice(s, RECORDING);
                (state["running"] == false && state["notStarted"] == 1).then_some(())
            })?;
            // No file and no capture run of FFmpeg (the probe and the listings are not recordings)
            assert!(
                media_files(&s.personal_folder).is_empty(),
                "{:?}",
                media_files(&s.personal_folder)
            );
            let recordings = ffmpeg_runs(&s.personal_folder)
                .into_iter()
                .filter(|argv| argv.iter().any(|a| a == "-i") && !argv.iter().any(|a| a == "-list_devices"))
                .count();
            assert_eq!(recordings, 0, "FFmpeg recorded without a window");
            Ok(())
        },
    );
}

/// A layout folder with one 300 x 300 display that shows the QR code of `text` (200 x 200) on a white screen, centred.
fn qr_screen(text: &str) -> Result<sx_e2e_client::history_fixture::FixtureFolder, String> {
    // The code as the QR tool draws it: RGBA pixels
    let code = sx_tools_data::qr::generate_qr_code(text, 200).ok_or("the QR generator made no code")?;
    let side = 300usize;
    // A white screen, the code pasted at (50, 50) row by row
    let mut screen = vec![255u8; side * side * 4];
    // One row of the code per iteration
    for row in 0..code.height as usize {
        let from = row * code.width as usize * 4;
        let to = ((50 + row) * side + 50) * 4;
        screen[to..to + code.width as usize * 4]
            .copy_from_slice(&code.data[from..from + code.width as usize * 4]);
    }
    let picture = sx_raster::RgbaImage::new(side as u32, side as u32, screen).map_err(|e| e.to_string())?;
    let png = sx_codecs::encode_png(&picture, &sx_codecs::PngOptions::default())
        .map_err(|e| format!("{e:?}"))?
        .bytes
        .ok_or("no PNG bytes")?;
    let folder = make_fixture_folder("mac-jobs-qr")?;
    std::fs::write(folder.folder.join("display-1.png"), png).map_err(|e| e.to_string())?;
    // One display at the origin, scale 1
    let bounds = json!({ "x": 0, "y": 0, "width": side, "height": side });
    let layout = json!({ "displays": [{
        "id": "1", "name": "QR", "bounds": bounds, "workArea": bounds,
        "scaleFactor": 1, "isPrimary": true, "image": "display-1.png",
    }] });
    std::fs::write(folder.folder.join("layout.json"), layout.to_string()).map_err(|e| e.to_string())?;
    Ok(folder)
}

/// Covers: [MAC-39][F-T-11] R-03: `QRCodeScanRegion` opens the QR window in region-scan mode; the picked region's code is
/// decoded into the window
#[test]
fn qr_code_scan_region_decodes_a_drawn_code_in_the_picked_region() {
    let text = "https://example.test/qr-region?id=42";
    let screen = qr_screen(text).expect("the QR screen");
    let options = options_with(&screen.folder, FAKE_WINDOWS);
    in_app(
        "qr_code_scan_region_decodes_a_drawn_code_in_the_picked_region",
        options,
        |s, _f| {
            // 1. The job opens the window and the overlay; nothing is decoded before the user picks
            fire(s, "QRCodeScanRegion", None)?;
            wait_window(s, "qr-code")?;
            wait_for(Duration::from_secs(15), "the overlay", || overlay_state(s))?;
            assert_eq!(text_in(s, "qr-code", "s-qr-content").unwrap_or_default(), "");
            // 2. The user drags a region around the code: its text appears in the window
            drag_region(s, (40.0, 40.0), (260.0, 260.0))?;
            wait_for(Duration::from_secs(20), "the decoded text", || {
                text_in(s, "qr-code", "s-qr-content").filter(|shown| shown == text)
            })
            .map_err(|e| format!("{e}: shows {:?}", text_in(s, "qr-code", "s-qr-content")))?;
            wait_overlay_gone(s)?;
            Ok(())
        },
    );
}

/// Covers: [MAC-39][F-T-12] R-03: Analyze image captures a region itself through the overlay (the window names the picture)
#[test]
fn analyze_image_captures_a_region_through_the_overlay() {
    in_fresh_app("analyze_image_captures_a_region_through_the_overlay", |s, _f| {
        window(s, "AnalyzeImage", "analyze-image")?;
        // 1. The Region button asks for a region: the overlay shows while the window keeps answering
        s.client.call(
            "ui.clickId",
            json!({ "id": "s-ai-region", "viewport": "analyze-image" }),
        )?;
        wait_for(Duration::from_secs(15), "the overlay", || overlay_state(s))?;
        // 2. The user drags a region: the window names its picture "Captured region"
        drag_region(s, (20.0, 20.0), (120.0, 80.0))?;
        wait_for(Duration::from_secs(20), "the region's picture", || {
            let tree = s.client.inspect("analyze-image").ok()?;
            texts_in(&tree)
                .iter()
                .any(|t| t == "Captured region")
                .then_some(())
        })?;
        wait_overlay_gone(s)?;
        Ok(())
    });
}

/// The FFmpeg of the machine, `None` when none runs (the video tools use the real one, as `video_tools.rs` does).
fn real_ffmpeg() -> Option<PathBuf> {
    let found = [
        "/opt/homebrew/bin/ffmpeg",
        "/usr/local/bin/ffmpeg",
        "/usr/bin/ffmpeg",
    ]
    .iter()
    .map(PathBuf::from)
    .find(|p| p.exists());
    // A candidate that does not run is no FFmpeg
    found.filter(|p| {
        Command::new(p)
            .arg("-version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    })
}

/// A 2-second clip (video or GIF, by the extension of `path`) made by FFmpeg's test source.
fn make_clip(program: &Path, path: &Path) -> Result<(), String> {
    let made = Command::new(program)
        .args([
            "-y",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc=size=32x32:rate=10",
            "-t",
            "2",
        ])
        .args(["-pix_fmt", "yuv420p"])
        .arg(path)
        .status()
        .map_err(|e| e.to_string())?;
    // FFmpeg must have written the clip
    if made.success() {
        Ok(())
    } else {
        Err(format!("FFmpeg made no clip at {}", path.display()))
    }
}

/// Covers: [MAC-39][F-T-18] R-10: `VideoTrimmer` carries a file: a missing one opens the window in the unreadable state, a
/// readable one shows that file and its length (2 s)
#[test]
fn the_video_trimmer_job_opens_the_window_on_its_file_and_length() {
    // Without FFmpeg no clip can be made or read
    let Some(program) = real_ffmpeg() else {
        eprintln!("skipped: no FFmpeg installed");
        return;
    };
    in_fresh_app(
        "the_video_trimmer_job_opens_the_window_on_its_file_and_length",
        |s, f| {
            let folder = f.picture.parent().expect("the fixture folder").to_path_buf();
            let video = folder.join("clip.mp4");
            make_clip(&program, &video)?;
            // 1. A file that is not there: the window opens and says the video could not be read
            fire(s, "VideoTrimmer", Some(&folder.join("gone.mp4")))?;
            wait_window(s, "video-trimmer")?;
            wait_for(Duration::from_secs(20), "the unreadable status", || {
                text_in(s, "video-trimmer", "vt-status").filter(|t| t == "The video could not be read.")
            })
            .map_err(|e| format!("{e}: shows {:?}", text_in(s, "video-trimmer", "vt-status")))?;
            // 2. A readable file: the window shows its path and its 2 s length
            fire(s, "VideoTrimmer", Some(&video))?;
            wait_for(Duration::from_secs(20), "the file", || {
                text_in(s, "video-trimmer", "vt-file").filter(|t| *t == video.to_string_lossy())
            })
            .map_err(|e| format!("{e}: shows {:?}", text_in(s, "video-trimmer", "vt-file")))?;
            wait_for(Duration::from_secs(20), "the length", || {
                text_in(s, "video-trimmer", "vt-duration").filter(|t| t.starts_with("Duration: 00:02"))
            })
            .map_err(|e| format!("{e}: shows {:?}", text_in(s, "video-trimmer", "vt-duration")))?;
            Ok(())
        },
    );
}

/// Covers: [MAC-39][F-T-19] R-10: `AnimatedGifTrimmer` carries a file: a missing one opens the window in the invalid state, a
/// readable one shows that file and its length (2 s)
#[test]
fn the_gif_trimmer_job_opens_the_window_on_its_file_and_length() {
    // Without FFmpeg no GIF can be made
    let Some(program) = real_ffmpeg() else {
        eprintln!("skipped: no FFmpeg installed");
        return;
    };
    in_fresh_app(
        "the_gif_trimmer_job_opens_the_window_on_its_file_and_length",
        |s, f| {
            let folder = f.picture.parent().expect("the fixture folder").to_path_buf();
            let gif = folder.join("clip.gif");
            make_clip(&program, &gif)?;
            // 1. A file that is not there: the window opens and says it is not a valid animated GIF
            fire(s, "AnimatedGifTrimmer", Some(&folder.join("gone.gif")))?;
            wait_window(s, "gif-trimmer")?;
            wait_for(Duration::from_secs(20), "the invalid status", || {
                text_in(s, "gif-trimmer", "gt-status").filter(|t| t == "This is not a valid animated GIF.")
            })
            .map_err(|e| format!("{e}: shows {:?}", text_in(s, "gif-trimmer", "gt-status")))?;
            // 2. A readable file: the window shows its path and its 2 s length
            fire(s, "AnimatedGifTrimmer", Some(&gif))?;
            wait_for(Duration::from_secs(20), "the file", || {
                text_in(s, "gif-trimmer", "gt-file").filter(|t| *t == gif.to_string_lossy())
            })
            .map_err(|e| format!("{e}: shows {:?}", text_in(s, "gif-trimmer", "gt-file")))?;
            wait_for(Duration::from_secs(20), "the length", || {
                text_in(s, "gif-trimmer", "gt-duration").filter(|t| t.starts_with("Duration: 00:02"))
            })
            .map_err(|e| format!("{e}: shows {:?}", text_in(s, "gif-trimmer", "gt-duration")))?;
            Ok(())
        },
    );
}

/// Covers: [MAC-39][F-T-16] R-10: `VideoConverter` carries a file: the window's input box holds it, a job without a file
/// leaves an open window as it is
#[test]
fn the_video_converter_job_opens_the_window_on_its_file() {
    in_fresh_app("the_video_converter_job_opens_the_window_on_its_file", |s, f| {
        let folder = f.picture.parent().expect("the fixture folder").to_path_buf();
        // The converter takes the path as it is (no probe), so any file serves
        let clip = folder.join("clip.mp4");
        std::fs::write(&clip, b"not a real video").map_err(|e| e.to_string())?;
        // 1. A job without a file: the window opens with an empty input
        window(s, "VideoConverter", "video-converter")?;
        assert_eq!(text_in(s, "video-converter", "vc-input").unwrap_or_default(), "");
        // 2. A job with a file: the input box holds that file
        fire(s, "VideoConverter", Some(&clip))?;
        wait_for(Duration::from_secs(20), "the file", || {
            text_in(s, "video-converter", "vc-input").filter(|t| *t == clip.to_string_lossy())
        })
        .map_err(|e| format!("{e}: shows {:?}", text_in(s, "video-converter", "vc-input")))?;
        Ok(())
    });
}
