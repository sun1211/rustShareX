//! R-09: a finished recording shows the after-capture window and its answer decides what happens to the file.
//!
//! Spec (`docs/flow/11-screen-recording.md` section 6, rebuild `deliver`): "the window opens only when the
//! `ShowAfterCaptureWindow` flag is set; Cancel leaves the file where it is and starts no task (the result is still `done`);
//! a new name renames the file unless that name already exists; the window's edited after-capture/after-upload flags apply
//! to this task only; then `runFileJob(path, settings)`." Card R-09 of `docs/plan/v3/08-task-cards.md`: "flag off -> no window,
//! file job runs; Continue with upload turned off -> no upload, the next recording uploads again; new name -> file renamed;
//! name taken -> old name kept, the other file unchanged; Cancel -> file still there, no task result, no history row; GIF
//! recording -> same". (The history row is not observable in this in-memory compose: it is checked, with a control that a
//! finished task does leave one, in `features/domain/tasks/tests/recording_review.rs`.)
//!
//! Bug: `recording.done` always sent the finished file straight to the file task (`FileCaptured`), and the recorder host
//! answered "keep the name" for the window, so no recording ever showed it.
//!
//! The tests drive the real app path: `compose` (the real recorder hub over the desktop's `DesktopScreens`, the real tasks
//! pipeline and upload engine), the real job commands (`recording.screen_active_window`, `recording.gif_active_window`,
//! `recording.stop`), the runtime-settings hook, and the window's answer through `tasks.answer`. Only the OS is scripted: the
//! active window and the screen (`ScriptedWindowInspector`, the `720p` layout), FFmpeg (a process double that writes the output
//! file) and the HTTP client (`HostHttp`, the custom file host that records each upload's file name).
//! Covers: [F-REC-22] [F-PIPE-02]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use sharex_desktop::app::FrameHook;
use sharex_desktop::compose::{Composed, compose};
use sharex_desktop::runtime_settings::frame_hook;
use sharex_desktop::upload_host::ProxiedHttp;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use sx_contracts::flags::AfterCaptureTasks;
use sx_contracts::ids::TaskId;
use sx_contracts::origin::Origin;
use sx_contracts::shared::task_list::TaskList;
use sx_feature_recording::commands::RecordingState;
use sx_feature_tasks::{AwaitKind, TaskState, TasksState};
use sx_geometry::{Physical, Rect};
use sx_kernel::Request;
use sx_kernel::runtime::{Runtime, RuntimeConfig};
use sx_kernel::scheduler::SystemClock;
use sx_platform::bundle::Platform;
use sx_platform::error::{PlatformError, PlatformResult};
use sx_platform::fake::{
    FakePaths, FixtureScreenCapturer, MemoryFileSystem, MemorySecureStore, ScriptedWindowInspector,
};
use sx_platform::fs::{FileSystem, Paths};
use sx_platform::net::{HttpClient, HttpOptions, HttpRequest, HttpResponse};
use sx_platform::process::{OutputLine, OutputStream, Process, ProcessOutput, ProcessRunner, SpawnRequest};
use sx_platform::windows::WindowInfo;
use sx_recording_model::state_machine::RecorderState;

/// The personal folder of the app under test (in the memory file system).
const PERSONAL: &str = "/p";
/// Where the custom file host receives the upload.
const HOST_URL: &str = "http://host.test/upload";
/// The FFmpeg of the settings (a file in the memory file system).
const FFMPEG: &str = "/opt/ffmpeg";
/// The banner the real `ffmpeg -version` prints; the locator accepts a program that prints it.
const BANNER: &str = "ffmpeg version 6.1.1 Copyright (c) 2000-2023 the FFmpeg developers";

/// One FFmpeg process: the probe prints the banner at once; a capture prints a frame and ends when it reads `q`; the second
/// pass of a GIF and a join end by themselves.
struct Fake {
    probe: bool,
    quit: Arc<AtomicBool>,
    lines: Vec<OutputLine>,
}

impl Process for Fake {
    fn write_stdin(&mut self, bytes: &[u8]) -> PlatformResult<()> {
        // `q` is how FFmpeg is asked to finish the file
        if bytes == b"q" {
            self.quit.store(true, Ordering::SeqCst);
        }
        Ok(())
    }
    fn next_line(&mut self, timeout: Duration) -> PlatformResult<Option<OutputLine>> {
        std::thread::sleep(timeout.min(Duration::from_millis(5)));
        // The frame line comes first
        if let Some(line) = self.lines.pop() {
            return Ok(Some(line));
        }
        // Closed once asked to end, quiet before
        if self.quit.load(Ordering::SeqCst) {
            Ok(None)
        } else {
            Err(PlatformError::TimedOut)
        }
    }
    fn wait(&mut self) -> PlatformResult<ProcessOutput> {
        // Only the probe has a banner
        Ok(ProcessOutput {
            code: Some(0),
            // The banner on standard output, as `ffmpeg -version` prints it
            stdout: if self.probe {
                BANNER.as_bytes().to_vec()
            } else {
                Vec::new()
            },
            stderr: Vec::new(),
        })
    }
    fn kill_tree(&mut self) -> PlatformResult<()> {
        self.quit.store(true, Ordering::SeqCst);
        Ok(())
    }
}

/// Starts the process doubles and writes the output file the way FFmpeg would.
struct Runner {
    fs: MemoryFileSystem,
}

impl ProcessRunner for Runner {
    fn spawn(&self, request: SpawnRequest) -> PlatformResult<Box<dyn Process>> {
        let probe = request.args == ["-version"];
        let out = request.args.last().cloned().unwrap_or_default();
        // The probe only prints the banner; every other run leaves its output file
        if !probe {
            self.fs.seed(Path::new(&out), b"video");
        }
        let concat = request.args.iter().any(|a| a == "concat");
        // The second pass reads the recorded file (an absolute `-i`) and ends by itself
        let encode = request
            .args
            .windows(2)
            .any(|w| w[0] == "-i" && w[1].starts_with('/'));
        let frame = OutputLine {
            stream: OutputStream::Stderr,
            text: "frame=    1 fps=0.0 q=0.0 size=       0kB time=00:00:00.00 bitrate=N/A speed=N/A"
                .to_owned(),
        };
        // Only a capture prints a frame; the probe, a join and an encode print none
        let lines = if probe || concat || encode {
            Vec::new()
        } else {
            vec![frame]
        };
        Ok(Box::new(Fake {
            probe,
            // A capture waits for `q`; the probe, a join and an encode end by themselves
            quit: Arc::new(AtomicBool::new(probe || concat || encode)),
            lines,
        }))
    }
}

/// The custom file host: records every request and answers with a link.
#[derive(Clone, Default)]
struct HostHttp {
    sent: Arc<Mutex<Vec<HttpRequest>>>,
}

impl HttpClient for HostHttp {
    fn request(&self, request: &HttpRequest, _options: &HttpOptions<'_>) -> PlatformResult<HttpResponse> {
        self.sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(request.clone());
        Ok(HttpResponse {
            status: 200,
            body: json!({ "link": "http://host.test/f/1" }).to_string().into_bytes(),
            url: request.url.clone(),
            ..HttpResponse::default()
        })
    }
}

/// The app as one run of it.
struct App {
    composed: Composed,
    hook: FrameHook,
    fs: MemoryFileSystem,
    host: HostHttp,
    /// The folder the recordings are written to.
    folder: String,
}

/// Starts the app the way `main` does with the scripted OS around it; the pipeline's file tasks upload to the host.
fn start() -> App {
    let fs = MemoryFileSystem::new();
    let host = HostHttp::default();
    let paths = FakePaths::new("/p-root");
    // The recordings go to `<documents>/ShareX/Screenshots`
    let folder = paths
        .documents()
        .join("ShareX")
        .join("Screenshots")
        .to_string_lossy()
        .into_owned();
    let mut platform = Platform::unsupported(Arc::new(fs.clone()), Arc::new(paths));
    platform.secure_store = Arc::new(MemorySecureStore::new());
    platform.http = Arc::new(host.clone());
    // FFmpeg is a file that prints its banner; recording it writes the output
    fs.seed(Path::new(FFMPEG), b"binary");
    platform.process = Arc::new(Runner { fs: fs.clone() });
    // The screen and the active window: one 1280 x 720 screen, a 400 x 300 window at (10, 10)
    let layout = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/display-layouts/720p");
    let screen = FixtureScreenCapturer::from_folder(&layout).unwrap();
    platform.displays = Arc::new(screen.clone());
    platform.capturer = Arc::new(screen);
    let windows = ScriptedWindowInspector::new();
    windows.set_windows(
        vec![WindowInfo {
            id: "w1".to_owned(),
            title: "Notes".to_owned(),
            process_name: "Notes".to_owned(),
            bounds: Rect::<Physical>::new(10.0, 10.0, 400.0, 300.0),
            is_minimized: false,
            is_maximized: false,
            parent_id: None,
        }],
        Some("w1"),
    );
    platform.windows = Arc::new(windows);
    let mut composed = compose(platform, Path::new(PERSONAL), &|_| None).expect("compose");
    // The runtime the shell attaches in `Shell::new`
    let runtime = Runtime::new(RuntimeConfig::default(), Arc::new(SystemClock::new()), None)
        .expect("start the runtime");
    composed.dispatcher.attach_runtime(runtime);
    composed
        .dispatcher
        .dispatch(Request::new("settings.load", Origin::Launch).params(json!({})))
        .expect("load");
    // The same hook `lib.rs` installs: the settings document reaches the pipeline (the flags of the file task)
    let http = Arc::new(ProxiedHttp::new(Arc::clone(&composed.platform.http)));
    let hook = frame_hook(
        Arc::clone(&composed.pipeline),
        PathBuf::from(PERSONAL),
        http,
        Box::new(|_| {}),
    );
    let mut app = App {
        composed,
        hook,
        fs,
        host,
        folder,
    };
    // The host is the custom uploader of the file destination, with no warnings and one try
    let uploader = json!({
        "Version": "20.0.0", "Name": "File host", "DestinationType": "ImageUploader, FileUploader",
        "RequestMethod": "POST", "RequestURL": HOST_URL, "Body": "MultipartFormData",
        "FileFormName": "file", "URL": "{json:link}"
    });
    app.set("uploaders", "CustomUploadersList", json!([uploader]));
    app.set("uploaders", "CustomFileUploaderSelected", json!(0));
    app.set("uploaders", "CustomImageUploaderSelected", json!(0));
    // The user's settings: a `.mp4` goes to the file destination, a `.gif` (a picture by its extension) to the image
    // destination, both the custom host; no warnings, one try
    for (path, value) in [
        // The file destination
        ("DefaultTaskSettings.FileDestination", json!("CustomFileUploader")),
        // The image destination
        (
            "DefaultTaskSettings.ImageDestination",
            json!("CustomImageUploader"),
        ),
        ("DefaultTaskSettings.AfterUploadJob", json!("None")),
        ("ShowLargeFileSizeWarning", json!(0)),
        ("ShowMultiUploadWarning", json!(false)),
        ("DisableUpload", json!(false)),
        ("MaxUploadFailRetry", json!(0)),
    ] {
        app.set("application", path, value);
    }
    (app.hook)(&mut app.composed.dispatcher);
    // The flags a finished recording's file task follows are the pipeline's own (the settings document does not reach them:
    // `runtime_settings` keeps `after_capture` as composed), so the pipeline is told to upload, as the settings of a user
    // who uploads would
    let mut flags = app.composed.pipeline.settings();
    flags.after_capture = AfterCaptureTasks::UPLOAD_IMAGE_TO_HOST.bits();
    app.composed.pipeline.configure(flags);
    app
}

impl App {
    /// A settings edit as the settings pages send it.
    fn set(&mut self, section: &str, path: &str, value: Value) {
        self.composed
            .dispatcher
            .dispatch(Request::new("settings.set", Origin::Ui).params(json!({
                "section": section, "path": path, "value": value,
            })))
            .expect("set a setting");
    }

    /// Pumps the app (hook, dispatcher) until `condition` holds, 10 s at most.
    fn wait(&mut self, what: &str, condition: impl Fn(&App) -> bool) {
        let end = Instant::now() + Duration::from_secs(10);
        // One round per pass: the hook, then the dispatcher's queue
        while !condition(self) {
            assert!(Instant::now() < end, "timed out waiting for {what}");
            (self.hook)(&mut self.composed.dispatcher);
            self.composed.dispatcher.pump(256);
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Records the active window with `job` (FFmpeg double), then stops: the finished file is handed over.
    fn record(&mut self, job: &str, after_capture: &str) {
        let settings = json!({
            "AfterCaptureJob": after_capture,
            "CaptureSettings": { "FFmpegOptions": {
                "overrideCLIPath": true, "cliPath": FFMPEG, "videoSource": "avfoundation"
            } }
        });
        let finished = self.recordings_done();
        self.composed
            .dispatcher
            .dispatch(Request::new(job, Origin::Job).params(json!({ "taskSettings": settings })))
            .expect("the recording job is accepted");
        // Wait until FFmpeg records, then stop it as the Stop button does
        self.wait("the recording", |a| {
            a.composed.recorder.snapshot().state == RecorderState::Recording
        });
        self.composed
            .dispatcher
            .dispatch(Request::new("recording.stop", Origin::Ui).params(json!({})))
            .unwrap();
        // The run ends: the completion command counted it
        self.wait("the run to end", |a| a.recordings_done() > finished);
    }

    /// How many runs ended with a file.
    fn recordings_done(&self) -> u32 {
        self.composed
            .dispatcher
            .view()
            .get::<RecordingState>()
            .map_or(0, |s| s.finished)
    }

    /// The state of a task, when the queue holds it.
    fn state_of(&self, id: u64) -> Option<TaskState> {
        self.composed
            .dispatcher
            .view()
            .get::<TasksState>()
            .and_then(|s| s.queue.get(TaskId(id)).map(|t| t.state))
    }

    /// The file the task holds.
    fn file_of(&self, id: u64) -> Option<String> {
        self.composed
            .dispatcher
            .view()
            .get::<TasksState>()
            .and_then(|s| s.queue.get(TaskId(id)).and_then(|t| t.file_path.clone()))
    }

    /// Waits for task `id` to ask the after-capture window.
    fn wait_for_window(&mut self, id: u64) {
        self.wait("the after-capture window", |a| {
            a.state_of(id) == Some(TaskState::AwaitingUser(AwaitKind::AfterCapture))
        });
    }

    /// The after-capture flags the window of task `id` offers (`None` when the task never asked a window).
    fn offered(&self, id: u64) -> Option<String> {
        self.composed
            .dispatcher
            .view()
            .get::<TasksState>()
            .and_then(|s| {
                s.queue
                    .get(TaskId(id))
                    .map(|t| t.payload["dialog"]["afterCapture"].clone())
            })
            .and_then(|flags| flags.as_str().map(str::to_owned))
    }

    /// The file name the window of task `id` shows.
    fn name_of(&self, id: u64) -> String {
        self.composed
            .dispatcher
            .view()
            .get::<TasksState>()
            .and_then(|s| {
                s.queue
                    .get(TaskId(id))
                    .map(|t| t.payload["dialog"]["fileName"].clone())
            })
            .and_then(|name| name.as_str().map(str::to_owned))
            .expect("the window shows a file name")
    }

    /// The errors the queue holds for task `id`.
    fn errors_of(&self, id: u64) -> Vec<String> {
        self.composed
            .dispatcher
            .view()
            .get::<TasksState>()
            .and_then(|s| s.queue.get(TaskId(id)).map(|t| t.errors.clone()))
            .unwrap_or_default()
    }

    /// Answers the window of task `id` the way it does: Continue with a name and the two flag sets.
    fn continue_with(&mut self, id: u64, name: &str, after_capture: &str) {
        let choice = json!({
            "fileName": name, "afterCapture": after_capture, "afterUpload": "None", "destination": null,
        })
        .to_string();
        self.answer(id, json!({ "choice": choice }));
    }

    /// Continue with the flags the window offered, only the name typed.
    fn continue_as_offered(&mut self, id: u64, name: &str) {
        let flags = self.offered(id).expect("the window offers flags");
        self.continue_with(id, name, &flags);
    }

    /// Sends the answer of the window and waits until the task ended.
    fn answer(&mut self, id: u64, decision: Value) {
        self.composed
            .dispatcher
            .dispatch(Request::new("tasks.answer", Origin::Control).params(json!({
                "task": id, "decision": decision,
            })))
            .unwrap();
        self.wait("the task to end", |a| {
            // Ended: gone from the queue (a cancelled window) or in an end state
            matches!(
                a.state_of(id),
                None | Some(TaskState::Completed | TaskState::Failed(_) | TaskState::Stopped)
            )
        });
    }

    /// The file names the host received, in order.
    fn uploaded(&self) -> Vec<String> {
        self.host
            .sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|r| r.method == "POST" && r.url == HOST_URL)
            .filter_map(|r| sx_e2e_client::service_hosts::multipart_file_name(&r.body))
            .collect()
    }

    /// The bytes of a file in the memory file system.
    fn bytes_of(&self, path: &str) -> Option<Vec<u8>> {
        self.fs.read(Path::new(path)).ok()
    }
}

/// The job settings of a run that asks for the window.
const WITH_WINDOW: &str = "ShowAfterCaptureWindow, UploadImageToHost";
/// The job settings of a run that does not ask for it.
const WITHOUT_WINDOW: &str = "UploadImageToHost";

/// Covers: [F-REC-22] R-09 row "flag off -> no window, file job runs"
#[test]
fn without_the_window_flag_the_recording_goes_straight_to_its_file_job() {
    let mut app = start();
    app.record("recording.screen_active_window", WITHOUT_WINDOW);
    let file = format!("{}/ScreenRecording-1.mp4", app.folder);
    // 1. The task never waits at a window (nobody answers one here): it uploads the recording and completes
    app.wait("the upload", |a| a.state_of(1) == Some(TaskState::Completed));
    assert_eq!(app.uploaded(), ["ScreenRecording-1.mp4"]);
    // 2. It holds the recording where the recorder wrote it, untouched, and asked nothing
    assert_eq!(app.file_of(1).as_deref(), Some(file.as_str()));
    assert_eq!(app.bytes_of(&file).as_deref(), Some(&b"video"[..]));
    assert_eq!(app.offered(1), None, "no window was asked");
}

/// Covers: [F-REC-22] R-09 row "Continue with upload turned off -> no upload, the next recording uploads again"
#[test]
fn continue_with_the_upload_off_uploads_nothing_and_the_next_recording_uploads_again() {
    let mut app = start();
    // 1. The first recording asks the window, which offers the upload; the user turns it off and continues
    app.record("recording.screen_active_window", WITH_WINDOW);
    app.wait_for_window(1);
    assert_eq!(app.offered(1).as_deref(), Some("UploadImageToHost"));
    assert_eq!(
        app.uploaded(),
        Vec::<String>::new(),
        "nothing runs before the answer"
    );
    app.continue_with(1, "ScreenRecording-1.mp4", "None");
    assert_eq!(app.state_of(1), Some(TaskState::Completed));
    assert_eq!(
        app.uploaded(),
        Vec::<String>::new(),
        "the upload was turned off for this task"
    );
    // 2. The next recording asks again and offers the upload again (the change was for the first task only); Continue as it
    // is uploads it
    app.record("recording.screen_active_window", WITH_WINDOW);
    app.wait_for_window(2);
    assert_eq!(app.offered(2).as_deref(), Some("UploadImageToHost"));
    let name = app.name_of(2);
    app.continue_as_offered(2, &name);
    assert_eq!(app.state_of(2), Some(TaskState::Completed));
    assert_eq!(app.uploaded(), [name]);
}

/// Covers: [F-REC-22] R-09 rows "new name -> file renamed" and "name taken -> old name kept, the other file unchanged"
#[test]
fn a_new_name_renames_the_recording_and_a_taken_name_keeps_the_old_one() {
    let mut app = start();
    // 1. A free name: the file is renamed, the task follows it, and the upload carries the new name
    app.record("recording.screen_active_window", WITH_WINDOW);
    app.wait_for_window(1);
    assert_eq!(
        app.name_of(1),
        "ScreenRecording-1.mp4",
        "the window starts from the recording's own name"
    );
    app.continue_as_offered(1, "Holiday.mp4");
    let renamed = format!("{}/Holiday.mp4", app.folder);
    assert_eq!(app.bytes_of(&renamed).as_deref(), Some(&b"video"[..]));
    assert_eq!(
        app.bytes_of(&format!("{}/ScreenRecording-1.mp4", app.folder)),
        None,
        "the old name is gone"
    );
    assert_eq!(app.file_of(1).as_deref(), Some(renamed.as_str()));
    // 2. A name that exists: the other file is not touched and the recording keeps the name it has
    let taken = format!("{}/taken.mp4", app.folder);
    app.fs.seed(Path::new(&taken), b"someone else's file");
    app.record("recording.screen_active_window", WITH_WINDOW);
    app.wait_for_window(2);
    let kept = app.file_of(2).expect("the second task holds its recording");
    let kept_name = app.name_of(2);
    assert_ne!(kept, taken, "the recording does not start under the taken name");
    app.continue_as_offered(2, "taken.mp4");
    assert_eq!(app.bytes_of(&taken).as_deref(), Some(&b"someone else's file"[..]));
    assert_eq!(app.bytes_of(&kept).as_deref(), Some(&b"video"[..]));
    assert_eq!(app.file_of(2), Some(kept));
    // 3. The host received the two files under the names they had when they were uploaded
    assert_eq!(app.uploaded(), ["Holiday.mp4".to_owned(), kept_name]);
}

/// Covers: [F-REC-22] R-09 row "Cancel -> file still there, no task result, no history row"
#[test]
fn cancel_leaves_the_recording_in_place_and_shows_no_task() {
    let mut app = start();
    app.record("recording.screen_active_window", WITH_WINDOW);
    app.wait_for_window(1);
    // The user presses Cancel in the window
    app.answer(1, json!("cancel"));
    // 1. The recording is where the recorder wrote it
    let file = format!("{}/ScreenRecording-1.mp4", app.folder);
    assert_eq!(app.bytes_of(&file).as_deref(), Some(&b"video"[..]));
    // 2. No task is kept: not in the queue, not in the list the main window draws, and nothing was uploaded
    assert_eq!(app.state_of(1), None);
    assert!(
        app.composed
            .dispatcher
            .view()
            .get::<TaskList>()
            .is_none_or(|l| l.rows.is_empty())
    );
    assert_eq!(app.uploaded(), Vec::<String>::new());
    // 3. The recorder still counts the run as finished (the result is `done`), so the next recording works
    assert_eq!(app.recordings_done(), 1);
    app.record("recording.screen_active_window", WITH_WINDOW);
    app.wait_for_window(2);
}

/// Covers: [F-REC-22] R-09 row "GIF recording -> same"
#[test]
fn a_gif_recording_shows_the_window_and_uploads_the_gif() {
    let mut app = start();
    app.record("recording.gif_active_window", WITH_WINDOW);
    app.wait_for_window(1);
    // The window shows the GIF's own name; Continue renames it and uploads
    assert_eq!(app.name_of(1), "ScreenRecording-1.gif");
    app.continue_as_offered(1, "Loop.gif");
    assert_eq!(
        app.state_of(1),
        Some(TaskState::Completed),
        "errors: {:?}",
        app.errors_of(1)
    );
    assert_eq!(
        app.bytes_of(&format!("{}/Loop.gif", app.folder)).as_deref(),
        Some(&b"video"[..])
    );
    assert_eq!(
        app.bytes_of(&format!("{}/ScreenRecording-1.gif", app.folder)),
        None
    );
    assert_eq!(app.uploaded(), ["Loop.gif"]);
}

/// Every file of the in-memory file system whose name is `name`, found by walking it from the root. A folder met twice (the
/// fake keeps `..` as a folder of its own) is walked once, and an entry without a name is skipped.
fn files_named(fs: &MemoryFileSystem, name: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut pending = vec![PathBuf::from("/")];
    // One folder per pass: its files are judged, its sub-folders walked later
    while let Some(folder) = pending.pop() {
        // A folder already walked (or one that cannot be listed) is skipped
        let Ok(entries) = fs.list(&folder) else {
            continue;
        };
        // Walking each folder once ends the loop even where the fake's paths loop back
        if !seen.insert(folder.clone()) {
            continue;
        }
        // Each entry is a folder to walk or a file to judge
        for entry in entries.into_iter().filter(|e| !e.name.is_empty()) {
            let path = folder.join(&entry.name);
            // A folder is walked later; a file with the name is a hit
            if entry.is_dir {
                pending.push(path);
            } else if entry.name == name {
                found.push(path);
            }
        }
    }
    found
}

/// Covers: [F-REC-22] R-09 safety: a typed name with a folder in it never moves the recording out of its folder. The spec is
/// silent on whether such a name is refused or ignored (owner question open), so only the safety property is asserted: the
/// recording stays at its path with its bytes and no file of that name exists outside the recordings folder.
#[test]
fn a_typed_name_with_a_folder_in_it_never_moves_the_recording() {
    let mut app = start();
    // Each name would put the file in another folder: above the recordings folder, and below it
    for (id, typed, base) in [(1, "../evil.mp4", "evil.mp4"), (2, "sub/x.mp4", "x.mp4")] {
        app.record("recording.screen_active_window", WITH_WINDOW);
        app.wait_for_window(id);
        let path = app.file_of(id).expect("the task holds its recording");
        app.continue_as_offered(id, typed);
        // 1. The recording is still where the recorder wrote it, with its bytes
        assert_eq!(
            app.bytes_of(&path).as_deref(),
            Some(&b"video"[..]),
            "the recording moved for {typed}"
        );
        // 2. Nothing of that name was written to the places the name points at (above the folder, below it)
        for place in [
            format!("{}/../{base}", app.folder),
            "/p-root/documents/ShareX/evil.mp4".to_owned(),
            format!("{}/sub/{base}", app.folder),
        ] {
            assert_eq!(app.bytes_of(&place), None, "{typed} wrote {place}");
        }
        // 3. Walking the whole file system finds the name nowhere but in the recordings folder itself
        let outside: Vec<_> = files_named(&app.fs, base)
            .into_iter()
            .filter(|p| p.parent() != Some(Path::new(&app.folder)))
            .collect();
        assert!(outside.is_empty(), "{typed} left {outside:?}");
    }
}
