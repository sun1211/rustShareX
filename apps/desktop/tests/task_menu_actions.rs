//! The actions of the right-click menu of a finished task work (BUG-11): `upload`, `trim-video`, `trim-gif`,
//! `beautify-image`, `add-effects`, `pin`, `analyze-image`, `combine-horizontal`, `combine-vertical`, `copy-file`,
//! `copy-image`, `copy-text`, `copy-thumbnail-file` and `copy-thumbnail-image` were greyed out (`UNAVAILABLE_ACTIONS`)
//! and `tasks.action` answered `not-available-yet` for each of them.
//!
//! Spec (`$TS` = commit `6f1119d1`, read with `git show 6f1119d1:<path>`; the original is `UploadInfoManager` and
//! `UploadInfoStatus`):
//! - `packages/core/src/services/task-actions-service.ts:228-260` the copy actions: `copy-file` and `copy-thumbnail-file`
//!   put the file (thumbnail file) on the clipboard as a file drop list; `copy-image` and `copy-thumbnail-image` put the
//!   picture of the (thumbnail) file on it; `copy-text` puts the text of a text file on it; each needs its file to exist
//!   (and to be a picture / a text file) and answers `not-applicable` otherwise.
//! - `task-actions-service.ts:261-311` upload (an existing file is sent again), edit/beautify/effects/pin (the first
//!   image file), trim video / trim GIF / analyze image (a video / a GIF / a picture), combine (the existing pictures of
//!   the selection in selection order; fewer than two is `not-applicable`); `:192` a selection that vanished is
//!   `unknown-task`; `:55` the answer is `{ done: true }` or `{ done: false, reason }`.
//! - `apps/desktop/src/main/index.ts:539-550` what each hook does: beautify opens the editor on the file with the
//!   Background panel, add-effects opens the Image effects window on it, pin pins the file, `toolHooks`
//!   (`index.ts:512-515`) open the video trimmer, the GIF trimmer and the Analyze image window on the file, combine
//!   (`:544-548`) joins the pictures with the default combiner options (`Vertical`, `LeftOrTop`, no space, no wrap) and the
//!   chosen orientation and "runs it as an image task" (`packages/core/src/services/image-tools-service.ts:107-120`).
//!   Upload: the same handler is wired for the History window (`index.ts:1093`) and the toast (`index.ts:528`); the
//!   original enables it in the main window (`UploadInfoManager.Upload`). The `$TS` main window does not wire it
//!   (`index.ts:536-559`, no `uploadFile`), so it is the one borderline case of this file (see the report).
//! - `packages/core/src/features/task-actions/model.ts:104-156` `buildTaskContextMenu`: an entry that does not apply is
//!   not listed; `:139-142` upload needs the file, resize/trim/beautify/effects/pin/analyze need the picture, trim video
//!   needs a video, trim GIF a GIF; `:150-153` combine needs two picture files in the selection.
//! - Actions that `$TS` itself keeps disabled (`task-actions-service.ts:82-84` `PENDING_ACTIONS` with no handler:
//!   `download`, `resize-image`, `delete-remote`, `shorten-url`, `share-url`, `lens-search`, `bing-search`, `show-qr`,
//!   `ocr`) are out of scope: the last test pins that they stay as `$TS` has them.
//!
//! Real: `compose()`, the real `tasks.action` command, the real menu builder with the production `UNAVAILABLE_ACTIONS`
//! list. Faked, at the OS boundary only: the file system (in memory), the clipboard, the launcher, the network (a host
//! that records what it was sent) and the process runner (an FFmpeg that prints a banner).
//!
//! Covers: [F-TASK-25] [F-TASK-27] [F-TASK-29] [FS-16-05] [FS-19-07]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use sharex_desktop::app::FrameHook;
use sharex_desktop::compose::{Composed, compose};
use sharex_desktop::runtime_settings::frame_hook;
use sharex_desktop::upload_host::ProxiedHttp;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use sx_contracts::flags::AfterCaptureTasks;
use sx_contracts::ids::TaskId;
use sx_contracts::origin::Origin;
use sx_feature_effects::EffectsWindowState;
use sx_feature_main_window::task_menu::{
    TaskFacts, TaskMenuContext, TaskMenuEntry, UNAVAILABLE_ACTIONS, build_task_context_menu, status_of,
};
use sx_feature_tasks::{TaskRecord, TaskState, TasksState};
use sx_feature_tools_video::gif::GifState;
use sx_feature_tools_video::trimmer::TrimmerState;
use sx_kernel::runtime::{Runtime, RuntimeConfig};
use sx_kernel::scheduler::SystemClock;
use sx_kernel::{CommandError, Request};
use sx_platform::bundle::Platform;
use sx_platform::clipboard::Clipboard;
use sx_platform::error::{PlatformError, PlatformResult};
use sx_platform::fake::{
    FakePaths, FakeProcessRunner, MemoryFileSystem, MemorySecureStore, ProcessRule, RecordingClipboard,
    RecordingLauncher,
};
use sx_platform::fs::FileSystem;
use sx_platform::net::{HttpClient, HttpOptions, HttpRequest, HttpResponse};
use sx_platform::process::ProcessOutput;
use sx_raster::RgbaImage;

/// The personal folder of the fake machine.
const PERSONAL: &str = "/root/personal";
/// The address of the custom uploader the settings name (the fake host answers it).
const UPLOAD_URL: &str = "https://uploads.example.test/upload";
/// The link the fake host answers (`{json:link}` of the uploader).
const LINK: &str = "https://uploads.example.test/f/1";
/// A green picture colour.
const GREEN: [u8; 4] = [10, 200, 30, 255];
/// A red picture colour.
const RED: [u8; 4] = [220, 20, 20, 255];
/// A blue picture colour.
const BLUE: [u8; 4] = [20, 40, 230, 255];
/// The text of the text file task: two lines (CRLF) and non-ASCII letters, copied as they are.
const NOTE: &str = "first line\r\nsecond line: caf\u{e9} \u{4e2d}";
/// What `ffmpeg -hide_banner -i clip.mp4` prints for a ten second video.
const FFMPEG_BANNER: &str = "Input #0, mov,mp4, from 'clip.mp4':\n  Duration: 00:00:10.00, start: 0.000000, bitrate: 800 kb/s\n  \
    Stream #0:0: Video: h264 (High), yuv420p, 640x360, 800 kb/s, 30 fps, 30 tbr\n";

// ---------------------------------------------------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------------------------------------------------

/// Decodes a PNG into its size and RGBA bytes; `None` when the bytes are no PNG.
fn decode_png(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut reader = png::Decoder::new(bytes).read_info().ok()?;
    let mut buffer = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buffer).ok()?;
    buffer.truncate(info.buffer_size());
    // The encoder writes RGB for an opaque picture and RGBA otherwise; both are read as RGBA
    let rgba = match info.color_type {
        png::ColorType::Rgba => buffer,
        png::ColorType::Rgb => buffer.chunks(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        // Other colour types are not what the encoder writes
        png::ColorType::Grayscale | png::ColorType::GrayscaleAlpha | png::ColorType::Indexed => return None,
    };
    Some((info.width, info.height, rgba))
}

/// Decodes a JPEG (the thumbnails are JPEG) into its size and RGBA bytes, with the `image` crate.
fn decode_jpeg(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let picture = image::load_from_memory_with_format(bytes, image::ImageFormat::Jpeg).ok()?;
    let rgba = picture.to_rgba8();
    Some((rgba.width(), rgba.height(), rgba.into_raw()))
}

/// The pixel `(x, y)` of a decoded picture.
fn pixel(picture: &(u32, u32, Vec<u8>), x: u32, y: u32) -> [u8; 4] {
    let at = ((y * picture.0 + x) * 4) as usize;
    [
        picture.2[at],
        picture.2[at + 1],
        picture.2[at + 2],
        picture.2[at + 3],
    ]
}

/// Whether two colours differ by at most `tolerance` in every channel (JPEG is lossy).
fn near(a: [u8; 4], b: [u8; 4], tolerance: u8) -> bool {
    a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= tolerance)
}

/// A GIF89a of three 8x8 frames (10, 20 and 30 centiseconds) with no colour tables, as the GIF format lays it out.
fn three_frame_gif() -> Vec<u8> {
    let mut out = b"GIF89a".to_vec();
    // Logical screen descriptor: 8 x 8, no global colour table, background 0, no aspect ratio
    out.extend([8, 0, 8, 0, 0, 0, 0]);
    // The Netscape extension asks for an endless loop
    out.extend([0x21, 0xff, 11]);
    out.extend(b"NETSCAPE2.0");
    out.extend([3, 1, 0, 0, 0]);
    // Each frame: graphic control (delay), image descriptor covering the screen, one LZW sub-block
    for delay in [10u8, 20, 30] {
        out.extend([0x21, 0xf9, 4, 0, delay, 0, 0, 0]);
        out.extend([0x2c, 0, 0, 0, 0, 8, 0, 8, 0, 0, 2, 1, 0x44, 0]);
    }
    // The trailer ends the stream
    out.push(0x3b);
    out
}

/// The uploaders document: one custom uploader that posts the file as multipart form data to [`UPLOAD_URL`].
fn uploaders_document() -> String {
    json!({
        "CustomUploadersList": [{
            "Version": "17.0.0", "Name": "e2e", "DestinationType": "ImageUploader, TextUploader, FileUploader",
            "RequestMethod": "POST", "RequestURL": UPLOAD_URL,
            "Body": "MultipartFormData", "FileFormName": "file", "URL": "{json:link}"
        }],
        "CustomImageUploaderSelected": 0, "CustomTextUploaderSelected": 0, "CustomFileUploaderSelected": 0
    })
    .to_string()
}

/// The application document: pictures, texts and other files go to the custom uploader.
fn application_document() -> String {
    json!({ "DefaultTaskSettings": {
        "ImageDestination": "CustomImageUploader", "TextDestination": "CustomTextUploader",
        "ImageFileDestination": "CustomFileUploader", "TextFileDestination": "CustomFileUploader",
        "FileDestination": "CustomFileUploader"
    } })
    .to_string()
}

// ---------------------------------------------------------------------------------------------------------------------
// The fake network host
// ---------------------------------------------------------------------------------------------------------------------

/// The fake upload host: records every request it is sent and answers with the status it was told.
#[derive(Clone)]
struct Host {
    seen: Arc<Mutex<Vec<HttpRequest>>>,
    status: Arc<Mutex<u16>>,
}

impl Host {
    /// A host that answers 200 with the link.
    fn new() -> Self {
        Self {
            seen: Arc::default(),
            status: Arc::new(Mutex::new(200)),
        }
    }

    /// The requests so far, oldest first.
    fn requests(&self) -> Vec<HttpRequest> {
        self.seen.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// The status the next answers carry.
    fn answer_with(&self, status: u16) {
        *self.status.lock().unwrap_or_else(PoisonError::into_inner) = status;
    }
}

impl HttpClient for Host {
    fn request(&self, request: &HttpRequest, _options: &HttpOptions<'_>) -> PlatformResult<HttpResponse> {
        // A request to anything but the uploader's address is a bug of the code under test
        if !request.url.starts_with("https://uploads.example.test/") {
            return Err(PlatformError::Invalid(format!(
                "unexpected host: {}",
                request.url
            )));
        }
        self.seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(request.clone());
        let status = *self.status.lock().unwrap_or_else(PoisonError::into_inner);
        // 200 carries the link in JSON, anything else an error body
        let body = if status == 200 {
            json!({ "link": LINK }).to_string()
        } else {
            json!({ "error": "the host refused" }).to_string()
        };
        Ok(HttpResponse {
            status,
            headers: Vec::new(),
            body: body.into_bytes(),
            url: request.url.clone(),
        })
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The app
// ---------------------------------------------------------------------------------------------------------------------

/// The editor session as the tests see it: (the file, the Background panel is open, the picture size).
type EditorSession = (Option<String>, bool, Option<(u32, u32)>);

/// One expectation of the menu test: an action id and `Some(false)` when listed and enabled, `None` when not listed.
type MenuWant<'a> = (&'a str, Option<bool>);

/// One selection of the menu test: what it is, its tasks and the entries that must hold for it.
type MenuRow<'a> = (&'a str, Vec<u64>, Vec<MenuWant<'a>>);

/// What the windows of the app show right now (every window an action opens, in one value so that "nothing else opened"
/// is checked together with "the right one opened").
#[derive(Debug, Default, PartialEq)]
struct Windows {
    /// The editor session: (the file, the Background panel is open, the picture size).
    editor: Option<EditorSession>,
    /// The Image effects window: (times opened, its file).
    effects: (u64, Option<String>),
    /// The sizes of the pinned pictures.
    pins: Vec<(u32, u32)>,
    /// The Analyze image window: (its file, the picture it holds is the file's own bytes).
    analyze: Option<(Option<String>, bool)>,
    /// The video trimmer: (times opened, a video is open, its file, its length in seconds).
    trimmer: (u64, bool, Option<String>, f64),
    /// The GIF trimmer: (times opened, a GIF is open, its file, its frame count).
    gif: (u64, bool, Option<String>, usize),
}

/// Everything an action could change; a refused action must leave all of it as it was.
#[derive(Debug, PartialEq)]
struct World {
    windows: Windows,
    clipboard_text: Option<String>,
    clipboard_files: Vec<PathBuf>,
    clipboard_image: Option<Vec<u8>>,
    requests: usize,
    tasks: usize,
}

/// The composed app on fakes, the way `main` builds it.
struct App {
    composed: Composed,
    hook: FrameHook,
    fs: MemoryFileSystem,
    clipboard: RecordingClipboard,
    launcher: RecordingLauncher,
    host: Host,
    process: FakeProcessRunner,
}

impl App {
    /// Starts the app: compose, load the settings documents, install the runtime settings hook, run one frame.
    fn start() -> Self {
        let fs = MemoryFileSystem::new();
        // The user's settings: the custom uploader is the destination of everything
        fs.seed(
            Path::new(&format!("{PERSONAL}/UploadersConfig.json")),
            uploaders_document().as_bytes(),
        );
        fs.seed(
            Path::new(&format!("{PERSONAL}/ApplicationConfig.json")),
            application_document().as_bytes(),
        );
        // An FFmpeg on the PATH: the file exists and prints its banner for `-version` and for a probe
        fs.seed(Path::new("/fakebin/ffmpeg"), b"ffmpeg");
        let process = FakeProcessRunner::with_fs(fs.clone());
        process.rule(ProcessRule {
            program: Some("ffmpeg".to_owned()),
            arg: Some("-version".to_owned()),
            output: ProcessOutput {
                code: Some(0),
                stdout: b"ffmpeg version 6.1.1 Copyright (c) 2000-2023 the FFmpeg developers\n".to_vec(),
                ..ProcessOutput::default()
            },
            writes_last_arg: None,
        });
        process.rule(ProcessRule {
            program: Some("ffmpeg".to_owned()),
            arg: Some("-hide_banner".to_owned()),
            output: ProcessOutput {
                code: Some(1),
                stderr: FFMPEG_BANNER.as_bytes().to_vec(),
                ..ProcessOutput::default()
            },
            writes_last_arg: None,
        });
        let clipboard = RecordingClipboard::new();
        let launcher = RecordingLauncher::new();
        let host = Host::new();
        let mut platform = Platform::unsupported(Arc::new(fs.clone()), Arc::new(FakePaths::new("/root")));
        // The settings save splits secrets off first, so a secret store must exist
        platform.secure_store = Arc::new(MemorySecureStore::new());
        platform.clipboard = Arc::new(clipboard.clone());
        platform.launcher = Arc::new(launcher.clone());
        platform.http = Arc::new(host.clone());
        platform.process = Arc::new(process.clone());
        // FFmpeg is looked for on the PATH of the environment `compose` is given
        let env = |key: &str| (key == "PATH").then(|| "/fakebin".to_owned());
        let mut composed = compose(platform, Path::new(PERSONAL), &env).expect("compose");
        // The runtime the shell attaches in `Shell::new`: task steps, jobs and effects run through it
        let runtime = Runtime::new(RuntimeConfig::default(), Arc::new(SystemClock::new()), None)
            .expect("start the runtime");
        composed.dispatcher.attach_runtime(runtime);
        composed
            .dispatcher
            .dispatch(Request::new("settings.load", Origin::Launch).params(json!({})))
            .expect("load the settings");
        // The same hook `lib.rs` installs: it hands the settings document to the pipeline and the upload step
        let http = Arc::new(ProxiedHttp::new(Arc::clone(&composed.platform.http)));
        let hook = frame_hook(
            Arc::clone(&composed.pipeline),
            PathBuf::from(PERSONAL),
            http,
            Box::new(|_| {}),
        );
        let mut app = Self {
            composed,
            hook,
            fs,
            clipboard,
            launcher,
            host,
            process,
        };
        app.frame();
        // A thumbnail 50 pixels wide for the tasks that ask for one (a fresh install makes none)
        let mut settings = app.composed.pipeline.settings();
        settings.thumbnail_width = 50;
        app.composed.pipeline.configure(settings);
        app
    }

    /// One frame of the app: the hooks look at the settings and the pipeline.
    fn frame(&mut self) {
        (self.hook)(&mut self.composed.dispatcher);
    }

    /// Runs what the app has queued until nothing runs: effects, job completions, timers.
    fn settle(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(20);
        // Each pass handles what has arrived; handled commands may start more work
        loop {
            // Effects run on one worker; once it answered, their completions are in the inbox
            if let Some(runtime) = self.composed.dispatcher.runtime() {
                runtime.effects.flush();
            }
            // New commands ran: their jobs and effects may need another pass
            if !self.composed.dispatcher.pump(256).is_empty() {
                continue;
            }
            let running = self
                .composed
                .dispatcher
                .runtime()
                .map_or(0, |runtime| runtime.jobs.running_count());
            // Nothing arrived and nothing runs: settled
            if running == 0 {
                break;
            }
            assert!(Instant::now() < deadline, "{running} jobs did not finish");
            // A job is still on its pool: wait a moment for its completion
            std::thread::sleep(Duration::from_millis(1));
        }
        self.frame();
    }

    /// Runs a command as the UI sends it and settles; returns the output or the error.
    fn run(&mut self, id: &str, params: Value) -> Result<Value, CommandError> {
        let done = self
            .composed
            .dispatcher
            .dispatch(Request::new(id, Origin::Ui).params(params))
            .map(|d| d.output);
        self.settle();
        done
    }

    /// `tasks.action` on `ids`, as the main window sends it; the answer (`done`, `reason`, `text`).
    fn action(&mut self, action: &str, ids: &[u64]) -> Value {
        self.run("tasks.action", json!({ "action": action, "ids": ids }))
            .unwrap_or_else(|e| panic!("tasks.action {action} failed: {e:?}"))
    }

    /// A capture of a `w` x `h` picture of one colour that is saved to a file (and gets a thumbnail when asked).
    fn image_task(&mut self, id: u64, w: u32, h: u32, colour: [u8; 4], thumbnail: bool) -> u64 {
        self.composed.pipeline.put_image(
            TaskId(id),
            RgbaImage::new(w, h, colour.repeat((w * h) as usize)).unwrap(),
        );
        let mut flags = AfterCaptureTasks::SAVE_IMAGE_TO_FILE;
        // A thumbnail next to the file when the task asks for one
        if thumbnail {
            flags |= AfterCaptureTasks::SAVE_THUMBNAIL_IMAGE_TO_FILE;
        }
        self.run(
            "tasks.start_image",
            json!({ "task": id, "blob": 0, "afterCapture": flags.bits() }),
        )
        .expect("start the capture");
        id
    }

    /// A finished task of an existing file with `bytes` at `path`.
    fn file_task(&mut self, id: u64, path: &str, bytes: &[u8]) -> u64 {
        self.fs.seed(Path::new(path), bytes);
        self.run(
            "tasks.start_file",
            json!({ "task": id, "path": path, "upload": false }),
        )
        .expect("start the file task");
        id
    }

    /// The record of a task.
    fn record(&self, id: u64) -> TaskRecord {
        self.records()
            .into_iter()
            .find(|r| r.id.0 == id)
            .unwrap_or_else(|| panic!("task {id} is not in the queue"))
    }

    /// Every record of the queue.
    fn records(&self) -> Vec<TaskRecord> {
        let view = self.composed.dispatcher.view();
        view.get::<TasksState>()
            .map(|s| s.queue.records.clone())
            .unwrap_or_default()
    }

    /// The file of a task.
    fn file_of(&self, id: u64) -> String {
        self.record(id).file_path.expect("the task has a file")
    }

    /// The bytes of a file in the fake file system.
    fn read(&self, path: &str) -> Vec<u8> {
        self.fs.read(Path::new(path)).expect("the file exists")
    }

    /// What the windows show now.
    fn windows(&self) -> Windows {
        let view = self.composed.dispatcher.view();
        let trimmer = view.get::<TrimmerState>().cloned().unwrap_or_default();
        let gif = view.get::<GifState>().cloned().unwrap_or_default();
        let effects = view.get::<EffectsWindowState>().cloned().unwrap_or_default();
        Windows {
            editor: self.composed.editor.active().map(|s| {
                (
                    s.path.clone(),
                    s.beautify,
                    s.image.as_ref().map(|i| (i.width(), i.height())),
                )
            }),
            effects: (effects.window_opens, effects.file),
            pins: self
                .composed
                .pin
                .entries()
                .iter()
                .map(|e| (e.picture.width(), e.picture.height()))
                .collect(),
            analyze: self.composed.image_tools.hub().analyze().map(|a| {
                // The window holds the bytes of the file it names
                let file = a.path.as_ref().and_then(|p| self.fs.read(Path::new(p)).ok());
                let same = file.is_some() && a.image.as_ref().map(|bytes| bytes.to_vec()) == file;
                (a.path.clone(), same)
            }),
            trimmer: (
                trimmer.window_opens,
                trimmer.opened,
                trimmer.input,
                trimmer.duration,
            ),
            gif: (gif.window_opens, gif.opened, gif.source, gif.frame_count),
        }
    }

    /// Everything an action could change.
    fn world(&self) -> World {
        World {
            windows: self.windows(),
            clipboard_text: self.clipboard.read_text().unwrap(),
            clipboard_files: self.clipboard.read_files().unwrap(),
            clipboard_image: self.clipboard.read_image().unwrap().map(|i| i.bytes.to_vec()),
            requests: self.host.requests().len(),
            tasks: self.records().len(),
        }
    }

    /// The menu the main window draws for these tasks: the real builder, the production unavailable list, the files
    /// checked in the fake file system.
    fn menu_of(&self, ids: &[u64]) -> Vec<TaskMenuEntry> {
        let exists = |path: &str| self.fs.exists(Path::new(path));
        // One status per selected task, as the grid builds them from the task's facts
        let statuses: Vec<_> = ids
            .iter()
            .map(|id| status_of(&facts_of(&self.record(*id)), &exists))
            .collect();
        let context = TaskMenuContext {
            action_names: Vec::new(),
            unavailable: UNAVAILABLE_ACTIONS.iter().map(|a| (*a).to_owned()).collect(),
        };
        build_task_context_menu(&statuses, &context)
    }
}

/// What the menu model reads of a task record.
fn facts_of(record: &TaskRecord) -> TaskFacts {
    TaskFacts {
        file_path: record.file_path.clone(),
        thumbnail_path: record.result.thumbnail_path.clone(),
        url: record.result.url.clone(),
        shortened_url: record.result.shortened_url.clone(),
        thumbnail_url: record.result.thumbnail_url.clone(),
        deletion_url: record.result.deletion_url.clone(),
        status: "Completed".to_owned(),
        error_count: record.errors.len(),
    }
}

/// Whether the menu lists `id`, and when it does whether the entry is disabled (depth first, submenus included).
fn disabled_in(menu: &[TaskMenuEntry], id: &str) -> Option<bool> {
    // Items answer for themselves, submenus for what they hold
    for entry in menu {
        // One arm per kind of entry
        match entry {
            TaskMenuEntry::Item {
                id: found, disabled, ..
            } if found == id => return Some(*disabled), // The entry itself answers
            TaskMenuEntry::Submenu { items, .. } => {
                // A match inside the submenu counts
                if let Some(inner) = disabled_in(items, id) {
                    return Some(inner);
                }
            }
            TaskMenuEntry::Item { .. } | TaskMenuEntry::Separator { .. } => {}
        }
    }
    None
}

/// The answer of a refused action (`$TS` `ActionResult`).
fn refused(reason: &str) -> Value {
    json!({ "done": false, "reason": reason, "text": null })
}

/// The answer of an action that ran.
fn done() -> Value {
    json!({ "done": true, "reason": null, "text": null })
}

/// The multipart upload request the custom uploader sends for `file_name` with `bytes` (RFC 7578): a POST to the
/// uploader's address whose body has one `file` part named after the file and holding exactly the file's bytes.
fn upload_request_problems(request: &HttpRequest, file_name: &str, bytes: &[u8]) -> Vec<String> {
    let mut problems = Vec::new();
    // Method and address
    if request.method != "POST" || request.url != UPLOAD_URL {
        problems.push(format!("sent {} {}", request.method, request.url));
    }
    // The body is multipart form data with a boundary
    let content_type = request
        .headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("content-type"))
        .map(|(_, value)| value.clone())
        .unwrap_or_default();
    // A multipart body announces its boundary in the Content-Type header
    if !content_type.starts_with("multipart/form-data; boundary=") {
        problems.push(format!("Content-Type is {content_type:?}"));
    }
    // The file part carries the form name `file` and the file's own name
    let part = format!("name=\"file\"; filename=\"{file_name}\"");
    // The part header is text; the file bytes follow it
    if !request.body.windows(part.len()).any(|w| w == part.as_bytes()) {
        problems.push(format!("the body has no part {part}"));
    }
    // The file's bytes are sent whole
    if !request.body.windows(bytes.len()).any(|w| w == bytes) {
        problems.push("the body does not hold the file's bytes".to_owned());
    }
    problems
}

/// Collects the failures of a table-driven test and fails once with all of them, so every action is reported.
fn assert_no_failures(what: &str, total: usize, failures: &[String]) {
    assert!(
        failures.is_empty(),
        "{what}: {} problems in {total} cases:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

// ---------------------------------------------------------------------------------------------------------------------
// Controls: what works today proves the harness reaches every observable
// ---------------------------------------------------------------------------------------------------------------------

/// Covers: [F-TASK-25] control, green before and after the fix.
/// The actions that already work reach the clipboard and the editor through `tasks.action`; a selection that vanished is
/// `unknown-task` for every action of this file; and each window and the upload host can be reached with the commands the
/// History window already sends, so the expectations of the tests below can be met.
#[test]
fn control_the_harness_sees_what_the_working_actions_and_the_history_commands_do() {
    let mut app = App::start();
    let a = app.image_task(1, 200, 100, GREEN, false);
    let file = app.file_of(a);
    // 1. Copy file path (works today) puts the path on the clipboard, as text
    assert_eq!(app.action("copy-file-path", &[a]), done());
    assert_eq!(app.clipboard.read_text().unwrap(), Some(file.clone()));
    // 2. Edit image (works today) opens the editor on the task's picture, without the Background panel
    assert_eq!(app.action("edit-image", &[a]), done());
    assert_eq!(
        app.windows().editor,
        Some((Some(file.clone()), false, Some((200, 100))))
    );
    // 3. A selection that is no longer in the list is `unknown-task` for each action of this file
    for action in [
        "upload",
        "trim-video",
        "trim-gif",
        "beautify-image",
        "add-effects",
        "pin",
        "analyze-image",
        "combine-horizontal",
        "combine-vertical",
        "copy-file",
        "copy-image",
        "copy-text",
        "copy-thumbnail-file",
        "copy-thumbnail-image",
    ] {
        assert_eq!(app.action(action, &[999]), refused("unknown-task"), "{action}");
    }
    // 4. The commands of the History window open the other windows on a file and reach the upload host
    let gif = app.file_task(2, "/g/anim.gif", &three_frame_gif());
    let video = app.file_task(3, "/v/clip.mp4", b"video");
    let (gif_file, video_file) = (app.file_of(gif), app.file_of(video));
    // The session `edit-image` opened is closed first: the editor holds one session at a time
    app.run("editor.close", json!({})).unwrap();
    assert_eq!(app.windows().editor, None);
    // Beautify (History window) opens the editor on the file with the Background panel open
    app.run("editor.beautify", json!({ "file": file })).unwrap();
    assert_eq!(
        app.windows().editor,
        Some((Some(file.clone()), true, Some((200, 100))))
    );
    app.run("pin.from_file", json!({ "file": file })).unwrap();
    app.run("effects.open", json!({ "file": file })).unwrap();
    app.run("tools_image.analyze.start", json!({ "file": file }))
        .unwrap();
    app.run("video_trimmer.open_window", json!({})).unwrap();
    app.run("video_trimmer.open", json!({ "path": video_file }))
        .unwrap();
    app.run("gif_tools.open_window", json!({})).unwrap();
    app.run("gif_tools.open", json!({ "path": gif_file })).unwrap();
    let windows = app.windows();
    assert_eq!(windows.pins, vec![(200, 100)]);
    assert_eq!(windows.effects, (1, Some(file.clone())));
    assert_eq!(windows.analyze, Some((Some(file.clone()), true)));
    assert_eq!(windows.trimmer, (1, true, Some(video_file), 10.0));
    assert_eq!(windows.gif, (1, true, Some(gif_file), 3));
    // 5. The upload command of the History window sends the file to the host, which answers the link
    app.run("tasks.job_file", json!({ "file": file })).unwrap();
    let requests = app.host.requests();
    assert_eq!(requests.len(), 1);
    let name = file.rsplit('/').next().unwrap();
    assert_eq!(
        upload_request_problems(&requests[0], name, &app.read(&file)),
        Vec::<String>::new()
    );
    // The upload is a new, finished task of the same file that holds the link
    let uploaded = app
        .records()
        .into_iter()
        .find(|r| r.id.0 != a && r.result.url.is_some());
    let uploaded = uploaded.expect("an uploaded task");
    assert_eq!(uploaded.state, TaskState::Completed);
    assert_eq!(uploaded.result.url.as_deref(), Some(LINK));
    assert_eq!(uploaded.file_path.as_deref(), Some(file.as_str()));
    // 6. A host that answers 500 fails the task it was sent for; the task has no link and an error
    let known: Vec<_> = app.records().iter().map(|r| r.id).collect();
    app.host.answer_with(500);
    app.run("tasks.job_file", json!({ "file": file })).unwrap();
    let failed: Vec<_> = app
        .records()
        .into_iter()
        .filter(|r| !known.contains(&r.id))
        .collect();
    assert_eq!(failed.len(), 1);
    assert_ne!(failed[0].state, TaskState::Completed);
    assert!(failed[0].result.url.is_none());
    assert!(!failed[0].errors.is_empty());
    // 7. The picture copy of the History window puts a PNG of the file on the clipboard, which the checks of the copy
    // tests read back: 200 x 100 pixels, every one green
    app.run("clipboard.copy_image", json!({ "filePath": file }))
        .unwrap();
    let copied = app
        .clipboard
        .read_image()
        .unwrap()
        .and_then(|i| decode_png(&i.bytes));
    let copied = copied.expect("a PNG on the clipboard");
    assert_eq!((copied.0, copied.1), (200, 100));
    assert!(copied.2.chunks(4).all(|c| c == GREEN));
    // 8. A capture saved with a thumbnail makes a JPEG 50 pixels wide, 25 high, green within the JPEG loss
    let with_thumbnail = app.image_task(9, 200, 100, GREEN, true);
    let thumbnail = app
        .record(with_thumbnail)
        .result
        .thumbnail_path
        .expect("a thumbnail file");
    let decoded = decode_jpeg(&app.read(&thumbnail)).expect("a JPEG thumbnail");
    assert_eq!((decoded.0, decoded.1), (50, 25));
    assert!(near(pixel(&decoded, 3, 3), GREEN, 4));
}

// ---------------------------------------------------------------------------------------------------------------------
// Copy actions
// ---------------------------------------------------------------------------------------------------------------------

/// Covers: [F-TASK-25] [FS-16-05]
/// Spec: `task-actions-service.ts:228-260` the five copy actions put exactly the file, the picture, the text, the
/// thumbnail file and the thumbnail picture of the first selected task on the clipboard and answer `{ done: true }`.
/// Bug: all five answered `not-available-yet` and the clipboard stayed empty.
#[test]
fn copy_actions_put_the_exact_content_on_the_clipboard() {
    let mut failures = Vec::new();
    let actions = [
        "copy-file",
        "copy-image",
        "copy-text",
        "copy-thumbnail-file",
        "copy-thumbnail-image",
    ];
    // One fresh app per action so that one failure cannot hide another
    for action in actions {
        let mut app = App::start();
        // A 200 x 100 green picture with its thumbnail and a text file, each task of its own
        let picture = app.image_task(1, 200, 100, GREEN, true);
        let note = app.file_task(2, "/t/note.txt", NOTE.as_bytes());
        // `copy-text` reads the text file, the others the picture
        let task = if action == "copy-text" { note } else { picture };
        // The clipboard holds something else first, so only a copy can change it
        app.clipboard.write_text("before").unwrap();
        let answer = app.action(action, &[task]);
        // The answer is `done`
        if answer != done() {
            failures.push(format!("{action}: answered {answer}, wanted {}", done()));
        }
        let record = app.record(task);
        let file = record.file_path.clone().unwrap();
        // What the clipboard must hold, by kind
        let problem = match action {
            // The file drop list holds the task's file alone
            "copy-file" => (app.clipboard.read_files().unwrap() != [PathBuf::from(&file)]).then(|| {
                format!(
                    "files on the clipboard: {:?}",
                    app.clipboard.read_files().unwrap()
                )
            }),
            // The picture: a PNG of the same size whose every pixel is the green of the capture
            "copy-image" => match app
                .clipboard
                .read_image()
                .unwrap()
                .and_then(|i| decode_png(&i.bytes))
            {
                Some(p) if (p.0, p.1) == (200, 100) && p.2.chunks(4).all(|c| c == GREEN) => None,
                Some(p) => Some(format!("picture {}x{} with other pixels", p.0, p.1)),
                None => Some("no picture on the clipboard".to_owned()),
            },
            // The text of the file, byte for byte
            "copy-text" => (app.clipboard.read_text().unwrap().as_deref() != Some(NOTE))
                .then(|| format!("text on the clipboard: {:?}", app.clipboard.read_text().unwrap())),
            // The thumbnail file alone
            "copy-thumbnail-file" => {
                let thumbnail = record.result.thumbnail_path.clone().unwrap_or_default();
                (app.clipboard.read_files().unwrap() != [PathBuf::from(&thumbnail)]).then(|| {
                    format!(
                        "files on the clipboard: {:?}, thumbnail file {thumbnail:?}",
                        app.clipboard.read_files().unwrap()
                    )
                })
            }
            // The thumbnail picture: the size and the colour of the thumbnail file
            "copy-thumbnail-image" => {
                let thumbnail = record.result.thumbnail_path.clone().unwrap_or_default();
                let want = decode_jpeg(&app.read(&thumbnail));
                let got = app
                    .clipboard
                    .read_image()
                    .unwrap()
                    .and_then(|i| decode_png(&i.bytes));
                // Both decoded: compare size and one pixel; otherwise name what failed
                match (want, got) {
                    (Some(w), Some(g))
                        if (w.0, w.1) == (g.0, g.1) && near(pixel(&g, 3, 3), pixel(&w, 3, 3), 4) =>
                    {
                        None
                    }
                    (Some(w), Some(g)) => {
                        Some(format!("thumbnail {}x{}, clipboard {}x{}", w.0, w.1, g.0, g.1))
                    }
                    (w, g) => Some(format!(
                        "thumbnail decoded: {}, clipboard picture: {}",
                        w.is_some(),
                        g.is_some()
                    )),
                }
            }
            other => Some(format!("no expectation for {other}")),
        };
        // A problem names what the clipboard held instead
        if let Some(problem) = problem {
            failures.push(format!("{action}: {problem}"));
        }
    }
    assert_no_failures("copy actions", actions.len(), &failures);
}

/// Covers: [F-TASK-25] [FS-16-05]
/// Spec: `task-actions-service.ts:228-260` a copy needs its file: a task whose file is gone, a file of the wrong kind
/// (`copy-image` of a text file, `copy-text` of a picture) and a task without a thumbnail answer `not-applicable` and
/// leave the clipboard, the windows, the host and the task list as they were.
#[test]
fn copy_and_other_actions_refuse_a_task_that_does_not_fit_and_change_nothing() {
    let mut app = App::start();
    // A picture with a thumbnail, a picture without one, a text file, a video, a GIF and a picture whose file is gone
    let picture = app.image_task(1, 200, 100, GREEN, true);
    let plain = app.image_task(2, 200, 100, RED, false);
    let note = app.file_task(3, "/t/note.txt", NOTE.as_bytes());
    let video = app.file_task(4, "/v/clip.mp4", b"video");
    let gif = app.file_task(5, "/g/anim.gif", &three_frame_gif());
    let gone = app.image_task(6, 200, 100, BLUE, false);
    let gone_file = app.file_of(gone);
    app.fs.delete(Path::new(&gone_file)).unwrap();
    // The clipboard holds something the actions must not touch
    app.clipboard.write_text("sentinel").unwrap();
    // (action, selection, why it does not fit)
    let rows: [(&str, Vec<u64>, &str); 22] = [
        ("copy-file", vec![gone], "its file is gone"),
        ("copy-image", vec![gone], "its file is gone"),
        ("copy-image", vec![note], "a text file is no picture"),
        ("copy-text", vec![picture], "a picture is no text file"),
        ("copy-text", vec![gone], "its file is gone"),
        ("copy-thumbnail-file", vec![plain], "it has no thumbnail"),
        ("copy-thumbnail-image", vec![plain], "it has no thumbnail"),
        ("upload", vec![gone], "its file is gone"),
        ("beautify-image", vec![note], "a text file is no picture"),
        ("beautify-image", vec![gone], "its file is gone"),
        ("add-effects", vec![note], "a text file is no picture"),
        ("pin", vec![note], "a text file is no picture"),
        ("pin", vec![gone], "its file is gone"),
        ("analyze-image", vec![note], "a text file is no picture"),
        ("trim-video", vec![picture], "a picture is no video"),
        ("trim-video", vec![gif], "a GIF is no video"),
        ("trim-gif", vec![picture], "a PNG is no GIF"),
        ("trim-gif", vec![video], "a video is no GIF"),
        (
            "combine-horizontal",
            vec![picture],
            "one picture cannot be combined",
        ),
        (
            "combine-vertical",
            vec![picture, note],
            "a text file does not count as a picture",
        ),
        (
            "combine-horizontal",
            vec![picture, gone],
            "a picture whose file is gone does not count",
        ),
        ("combine-vertical", vec![note], "no picture at all"),
    ];
    let mut failures = Vec::new();
    // Each row on the same app: after a refusal the world must be the one before it
    for (action, ids, why) in rows {
        let before = app.world();
        let answer = app.action(action, &ids);
        let after = app.world();
        // The answer is `not-applicable`
        if answer != refused("not-applicable") {
            failures.push(format!(
                "{action} on {ids:?} ({why}): answered {answer}, wanted {}",
                refused("not-applicable")
            ));
        }
        // And nothing was opened, copied, sent or added
        if after != before {
            failures.push(format!(
                "{action} on {ids:?} ({why}): changed the app:\n  before {before:?}\n  after  {after:?}"
            ));
        }
    }
    assert_no_failures("refusals", 22, &failures);
}

// ---------------------------------------------------------------------------------------------------------------------
// Window actions
// ---------------------------------------------------------------------------------------------------------------------

/// Covers: [F-TASK-27] [F-PIN-02] [FS-16-05]
/// Spec: `index.ts:539-550` and `:512-515`: each action opens its window on the task's file and nothing else opens.
/// Bug: all six answered `not-available-yet` and no window opened.
#[test]
fn window_actions_open_the_right_window_with_the_file_of_the_task() {
    let mut failures = Vec::new();
    let actions = [
        "beautify-image",
        "add-effects",
        "pin",
        "analyze-image",
        "trim-video",
        "trim-gif",
    ];
    // One fresh app per action
    for action in actions {
        let mut app = App::start();
        let picture = app.image_task(1, 200, 100, GREEN, false);
        let video = app.file_task(2, "/v/clip.mp4", b"video");
        let gif = app.file_task(3, "/g/anim.gif", &three_frame_gif());
        // The task each action runs on
        let task = match action {
            "trim-video" => video,
            "trim-gif" => gif,
            _ => picture,
        };
        let file = app.file_of(task);
        let answer = app.action(action, &[task]);
        // The answer is `done`
        if answer != done() {
            failures.push(format!("{action}: answered {answer}, wanted {}", done()));
        }
        // The window of the action and no other
        let want = match action {
            // The editor on the file with the Background panel open
            "beautify-image" => Windows {
                editor: Some((Some(file.clone()), true, Some((200, 100)))),
                ..Windows::default()
            },
            // The Image effects window on the file
            "add-effects" => Windows {
                effects: (1, Some(file.clone())),
                ..Windows::default()
            },
            // One pinned picture of the file's size
            "pin" => Windows {
                pins: vec![(200, 100)],
                ..Windows::default()
            },
            // The Analyze image window with the file and its bytes
            "analyze-image" => Windows {
                analyze: Some((Some(file.clone()), true)),
                ..Windows::default()
            },
            // The video trimmer with the video open: ten seconds, as the banner says
            "trim-video" => Windows {
                trimmer: (1, true, Some(file.clone()), 10.0),
                ..Windows::default()
            },
            // The GIF trimmer with the GIF open: three frames
            _ => Windows {
                gif: (1, true, Some(file.clone()), 3),
                ..Windows::default()
            },
        };
        let got = app.windows();
        // The windows are exactly the wanted ones
        if got != want {
            failures.push(format!("{action}: windows are\n  {got:?}\nwanted\n  {want:?}"));
        }
    }
    assert_no_failures("window actions", actions.len(), &failures);
}

// ---------------------------------------------------------------------------------------------------------------------
// Combine
// ---------------------------------------------------------------------------------------------------------------------

/// Covers: [F-TASK-29] [FS-19-04]
/// Spec: `task-actions-service.ts:301-311` and `index.ts:544-548`: the pictures of the selection, in selection order, are
/// joined with the default combiner options (no space, left/top aligned) in the chosen orientation, and the one picture
/// runs as a new image task (saved to a file). The selected tasks stay as they are.
/// Bug: both answered `not-available-yet` and no task was added.
#[test]
fn combine_joins_the_selected_pictures_in_selection_order_into_a_new_task() {
    let mut failures = Vec::new();
    // (action, size of the combined picture, the pixel inside the first picture, the pixel inside the second)
    let rows = [
        ("combine-horizontal", (12, 4), (1, 1), (7, 1)),
        ("combine-vertical", (6, 8), (1, 1), (1, 5)),
    ];
    // One fresh app per orientation
    for (action, size, first_at, second_at) in rows {
        let mut app = App::start();
        // Two 6 x 4 pictures: red (task 1) and blue (task 2); the selection is [blue, red]
        let red = app.image_task(1, 6, 4, RED, false);
        let blue = app.image_task(2, 6, 4, BLUE, false);
        let before = app.records();
        let answer = app.action(action, &[blue, red]);
        // The answer is `done`
        if answer != done() {
            failures.push(format!("{action}: answered {answer}, wanted {}", done()));
        }
        let records = app.records();
        // Exactly one task was added, and the two sources are untouched
        let added: Vec<_> = records
            .iter()
            .filter(|r| r.id.0 != red && r.id.0 != blue)
            .collect();
        // Exactly one new task is expected
        if added.len() != 1 || records.len() != before.len() + 1 {
            failures.push(format!("{action}: {} tasks were added, wanted 1", added.len()));
            continue;
        }
        // The new task finished and saved the combined picture
        let task = added[0];
        // A task without a file has nothing to check
        let Some(file) = task.file_path.clone() else {
            failures.push(format!(
                "{action}: the new task has no file (state {:?})",
                task.state
            ));
            continue;
        };
        // The new task ran to the end
        if task.state != TaskState::Completed {
            failures.push(format!("{action}: the new task is {:?}", task.state));
        }
        // The saved file must be a PNG
        let Some(picture) = decode_png(&app.read(&file)) else {
            failures.push(format!("{action}: the new task's file is no PNG"));
            continue;
        };
        // The size is the sum along the orientation and the common size across it
        if (picture.0, picture.1) != size {
            failures.push(format!(
                "{action}: combined picture is {}x{}, wanted {}x{}",
                picture.0, picture.1, size.0, size.1
            ));
            continue;
        }
        // The first selected picture (blue) comes first, the second (red) after it
        let got = (
            pixel(&picture, first_at.0, first_at.1),
            pixel(&picture, second_at.0, second_at.1),
        );
        // First selected picture first
        if got != (BLUE, RED) {
            failures.push(format!(
                "{action}: pixels {got:?}, wanted (blue, red) in selection order"
            ));
        }
    }
    assert_no_failures("combine", rows.len(), &failures);
}

// ---------------------------------------------------------------------------------------------------------------------
// Upload
// ---------------------------------------------------------------------------------------------------------------------

/// Covers: [F-TASK-25] [FS-16-05] [S-DEST-06]
/// Spec: `task-actions-service.ts:261-267` Upload sends the task's existing file again, as a new upload task, and answers
/// `{ done: true }`; the custom uploader posts it as multipart form data and the answer's link becomes the new task's
/// URL. The task it was started from keeps its own result.
/// Bug: `not-available-yet`, nothing was sent.
#[test]
fn upload_sends_the_file_to_the_host_and_adds_a_task_with_the_link() {
    let mut app = App::start();
    let source = app.image_task(1, 200, 100, GREEN, false);
    let file = app.file_of(source);
    let bytes = app.read(&file);
    let name = file.rsplit('/').next().unwrap().to_owned();
    let before = app.record(source);
    let answer = app.action("upload", &[source]);
    let mut problems = Vec::new();
    // The answer is `done`
    if answer != done() {
        problems.push(format!("answered {answer}, wanted {}", done()));
    }
    // Exactly one request reached the host, and it is the file's upload
    let requests = app.host.requests();
    // One request is expected
    if requests.len() == 1 {
        problems.extend(upload_request_problems(&requests[0], &name, &bytes));
    } else {
        problems.push(format!("{} requests reached the host, wanted 1", requests.len()));
    }
    // A new task holds the link; the source task is as it was
    let added: Vec<_> = app.records().into_iter().filter(|r| r.id.0 != source).collect();
    // One new task is expected
    if added.len() == 1 {
        let task = &added[0];
        // The new task is finished and has the link of the answer
        if task.state != TaskState::Completed || task.result.url.as_deref() != Some(LINK) {
            problems.push(format!(
                "the new task is {:?} with url {:?}",
                task.state, task.result.url
            ));
        }
        // It uploads the same file
        if task.file_path.as_deref() != Some(file.as_str()) {
            problems.push(format!("the new task has file {:?}", task.file_path));
        }
    } else {
        problems.push(format!("{} tasks were added, wanted 1", added.len()));
    }
    let after = app.record(source);
    // The source keeps its state, its file and its (empty) result
    if (after.state, &after.file_path, &after.result.url)
        != (before.state, &before.file_path, &before.result.url)
    {
        problems.push("the source task changed".to_owned());
    }
    assert!(problems.is_empty(), "upload: {}", problems.join("; "));
}

/// Covers: [F-TASK-25] [FS-16-05] [F-UP-14]
/// Spec: an upload the host refuses (status 500) fails the task that was added for it and gives no URL; the task it was
/// started from is unchanged, and nothing is copied. (`$TS` `task-actions-service.ts:261-267` reports `{ done: true }` once
/// the task is started; the failure lives in that task.)
#[test]
fn a_host_that_refuses_the_upload_fails_the_new_task_and_leaves_the_source_unchanged() {
    let mut app = App::start();
    let source = app.image_task(1, 200, 100, GREEN, false);
    app.clipboard.write_text("sentinel").unwrap();
    let before = app.record(source);
    // The host answers 500 to everything
    app.host.answer_with(500);
    app.action("upload", &[source]);
    let mut problems = Vec::new();
    // The file was offered to the host once
    if app.host.requests().is_empty() {
        problems.push("nothing was sent to the host".to_owned());
    }
    let added: Vec<_> = app.records().into_iter().filter(|r| r.id.0 != source).collect();
    // The added task failed with an error and has no URL
    match added.as_slice() {
        [task] => {
            // A failed upload is not completed and has no link
            if task.state == TaskState::Completed || task.result.url.is_some() || task.errors.is_empty() {
                problems.push(format!(
                    "the new task is {:?} with url {:?} and {} errors",
                    task.state,
                    task.result.url,
                    task.errors.len()
                ));
            }
        }
        other => problems.push(format!("{} tasks were added, wanted 1", other.len())),
    }
    let after = app.record(source);
    // The source keeps its state, its file and its (empty) result
    if (after.state, &after.file_path, &after.result.url)
        != (before.state, &before.file_path, &before.result.url)
    {
        problems.push("the source task changed".to_owned());
    }
    // A failed upload copies no link
    if app.clipboard.read_text().unwrap().as_deref() != Some("sentinel") {
        problems.push("the clipboard changed".to_owned());
    }
    assert!(problems.is_empty(), "failed upload: {}", problems.join("; "));
}

// ---------------------------------------------------------------------------------------------------------------------
// The menu
// ---------------------------------------------------------------------------------------------------------------------

/// Covers: [F-TASK-25] [FS-19-07]
/// Spec: `model.ts:104-156`: an entry that applies is listed and enabled; one that does not apply (no file, wrong kind of
/// file, one picture for combine) is not listed. The menu is the real builder with the production `UNAVAILABLE_ACTIONS`.
/// Bug: every entry that applies was listed greyed out.
#[test]
fn the_menu_offers_each_action_enabled_when_it_applies_and_not_at_all_when_it_does_not() {
    let mut app = App::start();
    let picture = app.image_task(1, 200, 100, GREEN, true);
    let second = app.image_task(2, 200, 100, RED, false);
    let note = app.file_task(3, "/t/note.txt", NOTE.as_bytes());
    let video = app.file_task(4, "/v/clip.mp4", b"video");
    let gif = app.file_task(5, "/g/anim.gif", &three_frame_gif());
    let gone = app.image_task(6, 200, 100, BLUE, false);
    let gone_file = app.file_of(gone);
    app.fs.delete(Path::new(&gone_file)).unwrap();
    // `Some(false)` is listed and enabled, `None` is not listed
    let on = Some(false);
    // (what the selection is, its tasks, the entries and their state)
    let rows: Vec<MenuRow<'_>> = vec![
        (
            "a picture with a thumbnail",
            vec![picture],
            vec![
                ("copy-file", on),
                ("copy-image", on),
                ("copy-thumbnail-file", on),
                ("copy-thumbnail-image", on),
                ("upload", on),
                ("beautify-image", on),
                ("add-effects", on),
                ("pin", on),
                ("analyze-image", on),
                ("copy-text", None),
                ("trim-video", None),
                ("trim-gif", None),
                ("combine-horizontal", None),
            ],
        ),
        (
            "a picture without a thumbnail",
            vec![second],
            vec![
                ("copy-thumbnail-file", None),
                ("copy-thumbnail-image", None),
                ("copy-image", on),
            ],
        ),
        (
            "a text file",
            vec![note],
            vec![
                ("copy-file", on),
                ("copy-text", on),
                ("upload", on),
                ("copy-image", None),
                ("beautify-image", None),
                ("add-effects", None),
                ("pin", None),
                ("analyze-image", None),
                ("trim-video", None),
            ],
        ),
        (
            "a video",
            vec![video],
            vec![
                ("trim-video", on),
                ("upload", on),
                ("trim-gif", None),
                ("beautify-image", None),
                ("copy-image", None),
            ],
        ),
        (
            "a GIF",
            vec![gif],
            vec![
                ("trim-gif", on),
                ("beautify-image", on),
                ("trim-video", None),
                ("copy-text", None),
            ],
        ),
        (
            "a picture whose file is gone",
            vec![gone],
            vec![
                ("copy-file", None),
                ("copy-image", None),
                ("upload", None),
                ("beautify-image", None),
                ("add-effects", None),
                ("pin", None),
                ("analyze-image", None),
            ],
        ),
        (
            "two pictures",
            vec![picture, second],
            vec![("combine-horizontal", on), ("combine-vertical", on)],
        ),
        (
            "one picture",
            vec![picture],
            vec![("combine-horizontal", None), ("combine-vertical", None)],
        ),
        (
            "a picture and a text file",
            vec![picture, note],
            vec![("combine-horizontal", None), ("combine-vertical", None)],
        ),
        (
            "a picture and a picture whose file is gone",
            vec![picture, gone],
            vec![("combine-horizontal", None), ("combine-vertical", None)],
        ),
    ];
    let mut failures = Vec::new();
    // Each selection builds its own menu
    for (what, ids, entries) in &rows {
        let menu = app.menu_of(ids);
        // Each entry is compared with what the spec says for this selection
        for (id, want) in entries {
            let got = disabled_in(&menu, id);
            // Listed and enabled, or not listed
            if got != *want {
                failures.push(format!(
                    "{what}: {id} is {got:?}, wanted {want:?} (Some(false) = listed and enabled)"
                ));
            }
        }
    }
    assert_no_failures("menu", rows.iter().map(|r| r.2.len()).sum(), &failures);
}

// ---------------------------------------------------------------------------------------------------------------------
// What `$TS` keeps disabled
// ---------------------------------------------------------------------------------------------------------------------

/// Covers: [F-TASK-25] [FS-19-07]
/// Spec: `task-actions-service.ts:82-84` lists `download`, `resize-image`, `delete-remote`, `shorten-url`, `share-url`,
/// `lens-search`, `bing-search`, `show-qr` and `ocr` as pending and `:338-339` answers `not-available-yet`; the menu lists
/// them disabled. They are not part of BUG-11: they must stay as `$TS` has them (control, green before and after).
#[test]
fn the_actions_that_the_ts_app_keeps_disabled_stay_disabled_and_answer_not_available_yet() {
    let mut app = App::start();
    let picture = app.image_task(1, 200, 100, GREEN, false);
    let mut failures = Vec::new();
    // Every one of the nine answers `not-available-yet` for a task that has a file
    for action in [
        "download",
        "resize-image",
        "delete-remote",
        "shorten-url",
        "share-url",
        "lens-search",
        "bing-search",
        "show-qr",
        "ocr",
    ] {
        let answer = app.action(action, &[picture]);
        // The `$TS` answer of an action with no handler
        if answer != refused("not-available-yet") {
            failures.push(format!("{action}: answered {answer}"));
        }
    }
    // The menu of a finished upload (file, URL and deletion URL) lists the entries it has, disabled
    let upload = TaskFacts {
        file_path: Some("/p/a.png".to_owned()),
        url: Some("https://uploads.example.test/f/a.png".to_owned()),
        deletion_url: Some("https://uploads.example.test/d/a".to_owned()),
        status: "Completed".to_owned(),
        ..TaskFacts::default()
    };
    let context = TaskMenuContext {
        action_names: Vec::new(),
        unavailable: UNAVAILABLE_ACTIONS.iter().map(|a| (*a).to_owned()).collect(),
    };
    let menu = build_task_context_menu(&[status_of(&upload, &|_| true)], &context);
    // The seven the menu builder lists (`shorten-url` and `share-url` are submenus of `$TS`'s shorteners, which it leaves empty)
    for action in [
        "download",
        "resize-image",
        "delete-remote",
        "lens-search",
        "bing-search",
        "show-qr",
        "ocr",
    ] {
        let got = disabled_in(&menu, action);
        // Listed and greyed out
        if got != Some(true) {
            failures.push(format!(
                "{action}: menu entry is {got:?}, wanted Some(true) (listed, disabled)"
            ));
        }
    }
    assert_no_failures("pending actions", 16, &failures);
    // The process runner was only asked what the trimmer asked (nothing here)
    assert!(app.process.spawned().is_empty());
    assert!(app.launcher.calls().is_empty());
}
