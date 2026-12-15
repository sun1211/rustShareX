//! The editor's Upload button and the Image effects window's Upload button start a real image task in the running desktop app
//! (BUG-08, BUG-09).
//!
//! Spec (`$TS` = commit `6f1119d1`, read with `git show 6f1119d1:<path>`; the original is `UploadManager.UploadImage`,
//! `TaskHelpers.ShowImageEditor` and `ImageEffectsViewModel.UploadAsync`):
//! - Editor Upload: `apps/desktop/src/main/index.ts:1182` `upload: async (png) => void (await pipeline.imageTasks.runImageTask({
//!   image: { bytes: png, format: "png" }, metadata: {}, taskSettings: uploadOnlyTaskSettings(<DefaultTaskSettings>) }))`, and
//!   `apps/desktop/src/main/editor-host.ts:19` "Original: UploadManager.UploadImage - the image task with only the upload after
//!   capture". `packages/core/src/features/editor/session.ts:123` `uploadOnlyTaskSettings`: `useDefaultAfterCaptureJob: false,
//!   afterCaptureJob: UploadImageToHost` and nothing else, while the after-upload job and the destinations stay those of the
//!   default task settings. Original `UploadManager.cs:389-405`: `AfterCaptureJob = UploadImageToHost`, then `RunImageTask`.
//! - The editor tells the user after the call: `editor-session-window.tsx:233` notice "Image is uploading." (the task runs on).
//! - Image effects Upload: `apps/desktop/src/main/index.ts:1185` `runTask: ... runImageTask({ image: { bytes: png, format:
//!   "png" }, taskSettings: <DefaultTaskSettings> })` (editor-host.ts:21 "A normal image task with the default task settings
//!   (Image effects' Upload image)"), original `TaskHelpers.cs:1611` `UploadImage = image => UploadManager.RunImageTask(
//!   image.Copy(), taskSettings)`. So the whole after-capture job of the default task settings runs on the effected picture, and
//!   with `UploadImageToHost` in it the picture is uploaded; `$TS` `apps/desktop/e2e/cov-d-image-effects.test.ts:105` "Upload
//!   image sends the effected picture through a normal image task": the host gets a multipart file whose name ends in `.png`.
//! - A failing upload: `image-task-service.ts` persist-recovery step ("Deviation X2: when nothing is on disk and a risky step
//!   follows, keep a copy so a failure never loses the capture", the copy is `<Recovery>/<file name>`), convention §11.4 "Upload
//!   fails: keep the file". The task ends failed and its result holds the host's error text, laid out as `describeUploadError`
//!   (`packages/core/src/features/uploaders/errors.ts:41`), with the original's message for an HTTP 500 `Response status code
//!   does not indicate success: 500 (Internal Server Error).`. `$TS` `apps/desktop/e2e/pipeline-flows.test.ts:80` "kept when
//!   the upload fails".
//!
//! The tests drive the real app path: `compose` (the real tasks pipeline, upload engine and editor hub), `settings.load`, the
//! runtime settings frame hook, `settings.set` for the destination, and the REAL windows (`EditorWindow` with the desktop's
//! `DesktopEditorServices` and `editor_host`; `EffectsWindow` with the library's `PlatformHost`) drawn in a kittest harness. The
//! intents a window returns are dispatched as the shell does. Only the OS is fake: the file system (in memory), the clipboard
//! and the HTTP client (`HostHttp`, which records every request and answers like the image host). A test with its own
//! `EditorServices` would pass while the app stays broken, so none is used.
//! Covers: [F-ED-02] [F-FX-03] [F-UP-05]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};
use sharex_desktop::app::FrameHook;
use sharex_desktop::compose::{Composed, compose};
use sharex_desktop::editor_host::{DesktopBackground, DesktopEditorServices, editor_host, settings_hook};
use sharex_desktop::logging::Logger;
use sharex_desktop::runtime_settings::frame_hook;
use sharex_desktop::upload_host::ProxiedHttp;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use sx_codecs::{PngOptions, decode_image, encode_png};
use sx_contracts::flags::AfterCaptureTasks;
use sx_contracts::ids::TaskId;
use sx_contracts::origin::Origin;
use sx_contracts::shared::task_list::{TaskList, TaskPhase, TaskRow};
use sx_feature_editor::hub::SessionRequest;
use sx_feature_editor::ui::EditorWindow;
use sx_feature_effects::EFFECTS_EN;
use sx_feature_effects::host::PlatformHost;
use sx_feature_effects::service::EffectsFiles;
use sx_feature_effects::ui::EffectsWindow;
use sx_feature_tasks::TasksState;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_kernel::runtime::{Runtime, RuntimeConfig};
use sx_kernel::scheduler::SystemClock;
use sx_kernel::{ReadView, Request};
use sx_platform::bundle::Platform;
use sx_platform::clipboard::Clipboard;
use sx_platform::error::PlatformResult;
use sx_platform::fake::{
    FakePaths, MemoryFileSystem, MemorySecureStore, RecordingClipboard, RecordingLauncher, ScriptedDialogs,
};
use sx_platform::fs::FileSystem;
use sx_platform::net::{HttpClient, HttpOptions, HttpRequest, HttpResponse};
use sx_raster::RgbaImage;
use sx_shell::intents::{Intent, Intents};
use sx_shell::windows::{WindowContent, WindowCx};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// The personal folder of the app under test (in the memory file system).
const PERSONAL: &str = "/p";
/// Where the image host receives the upload (the custom uploader of the document points here).
const HOST_URL: &str = "http://host.test/upload";
/// The link the host answers with.
const LINK: &str = "http://host.test/i/shot.png";
/// The error a host that answers 500 (no headers, body `{}`) leaves in the task's result, in the layout the spec gives:
/// `$TS` `packages/core/src/features/uploaders/errors.ts:41-55` `describeUploadError` (original `Uploader.ProcessError`):
/// "Error message:", the message, the request URL, the status line and the response text, each block after a blank line.
const HTTP_500: &str = "Error message:\nResponse status code does not indicate success: 500 (Internal Server Error).\n\nRequest URL:\nhttp://host.test/upload\n\nStatus code:\n(500) Internal Server Error\n\nResponse text:\n{}";

/// The image host: records every request it gets and answers with a link, or with 500 when told to.
#[derive(Clone, Default)]
struct HostHttp {
    sent: Arc<Mutex<Vec<HttpRequest>>>,
    failing: Arc<Mutex<bool>>,
}

impl HttpClient for HostHttp {
    fn request(&self, request: &HttpRequest, _options: &HttpOptions<'_>) -> PlatformResult<HttpResponse> {
        self.sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(request.clone());
        let failing = *self.failing.lock().unwrap_or_else(PoisonError::into_inner);
        // The host answers 500 while it is told to fail, otherwise a link in JSON
        Ok(HttpResponse {
            // The status of the answer
            status: if failing { 500 } else { 200 },
            // The body of the answer: nothing useful for a failure, the link for a success
            body: if failing {
                b"{}".to_vec()
            } else {
                json!({ "link": LINK }).to_string().into_bytes()
            },
            url: request.url.clone(),
            ..HttpResponse::default()
        })
    }
}

/// The app as one run of it: the real catalog over an in-memory platform, with the app's runtime settings hook.
struct App {
    composed: Composed,
    hooks: Vec<FrameHook>,
    fs: MemoryFileSystem,
    host: HostHttp,
    clipboard: RecordingClipboard,
}

/// Starts the app the way `main` does: compose, load the settings, make the host the image destination, install the hooks.
fn start(after_capture: &str) -> App {
    let fs = MemoryFileSystem::new();
    let host = HostHttp::default();
    let clipboard = RecordingClipboard::new();
    let mut platform = Platform::unsupported(Arc::new(fs.clone()), Arc::new(FakePaths::new("/p-root")));
    // The settings save splits secrets off first, so a secret store must exist
    platform.secure_store = Arc::new(MemorySecureStore::new());
    platform.http = Arc::new(host.clone());
    platform.clipboard = Arc::new(clipboard.clone());
    let mut composed = compose(platform, Path::new(PERSONAL), &|_| None).expect("compose");
    // The runtime the shell attaches in `Shell::new` (task steps run through it); the real clock, no waker
    let runtime = Runtime::new(RuntimeConfig::default(), Arc::new(SystemClock::new()), None)
        .expect("start the runtime");
    composed.dispatcher.attach_runtime(runtime);
    composed
        .dispatcher
        .dispatch(Request::new("settings.load", Origin::Launch).params(json!({})))
        .expect("load");
    // The host is the custom uploader of the image destination (the E2E's `useMockUploader`)
    let uploader = json!({
        "Version": "20.0.0", "Name": "Image host", "DestinationType": "ImageUploader, FileUploader",
        "RequestMethod": "POST", "RequestURL": HOST_URL, "Body": "MultipartFormData",
        "FileFormName": "file", "URL": "{json:link}"
    });
    let mut app = App {
        composed,
        hooks: Vec::new(),
        fs,
        host,
        clipboard,
    };
    app.set("uploaders", "CustomUploadersList", json!([uploader]));
    app.set("uploaders", "CustomImageUploaderSelected", json!(0));
    // The user's settings: a fixed name, no dated sub-folder (the paths stay the same on every day), the host as destination,
    // the link copied, no warnings; the default after-capture job
    for (path, value) in [
        ("SaveImageSubFolderPattern", json!("")),
        (
            "DefaultTaskSettings.UploadSettings.NameFormatPattern",
            json!("shot"),
        ),
        (
            "DefaultTaskSettings.ImageDestination",
            json!("CustomImageUploader"),
        ),
        ("DefaultTaskSettings.AfterUploadJob", json!("CopyURLToClipboard")),
        ("DefaultTaskSettings.AfterCaptureJob", json!(after_capture)),
        ("ShowLargeFileSizeWarning", json!(0)),
        ("ShowMultiUploadWarning", json!(false)),
        ("DisableUpload", json!(false)),
        // One try per upload (the `$TS` E2E settings do the same: `cov-d-main-window.test.ts:28`), so a 500 is asked once
        ("MaxUploadFailRetry", json!(0)),
    ] {
        app.set("application", path, value);
    }
    app.hooks = app_hooks(&app.composed);
    app.frame();
    app
}

/// The frame hooks `lib.rs` installs that matter here (the runtime settings, the editor options, the editor sessions and the
/// destination settings requests of the uploads): the document reaches the pipeline, and the editor hub and its tasks are
/// served every frame. Keep this list in step with `lib.rs`.
fn app_hooks(composed: &Composed) -> Vec<FrameHook> {
    // The same HTTP client holder `lib.rs` hands to the runtime settings hook
    let http = Arc::new(ProxiedHttp::new(Arc::clone(&composed.platform.http)));
    vec![
        frame_hook(
            Arc::clone(&composed.pipeline),
            PathBuf::from(PERSONAL),
            http,
            Box::new(|_| {}),
        ),
        settings_hook(composed.editor.clone()),
        sharex_desktop::editor_host::frame_hook(
            sx_catalog::editor_tasks::EditorTasks::new(
                composed.editor.clone(),
                Arc::clone(&composed.pipeline),
            ),
            composed.editor_uploads.clone(),
        ),
        // `lib.rs` also opens the destination settings page of an upload to a destination that is not set up (R-18)
        sharex_desktop::upload_host::settings_hook(composed.upload_settings.clone()),
    ]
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

    /// One frame of the app: every hook looks at the settings and the windows.
    fn frame(&mut self) {
        for hook in &mut self.hooks {
            hook(&mut self.composed.dispatcher);
        }
    }

    /// The task rows the main window would draw.
    fn rows(&self) -> Vec<TaskRow> {
        self.composed
            .dispatcher
            .view()
            .get::<TaskList>()
            .map(|l| l.rows.clone())
            .unwrap_or_default()
    }

    /// The one picture in the recovery folder (convention §11.4: a failed upload leaves the capture there); its name is the
    /// pipeline's own, so the test reads whatever the single file is called.
    fn recovery_copy(&self) -> Vec<u8> {
        let names = self.names_in("/p/Recovery");
        // Exactly one capture was kept
        assert_eq!(names.len(), 1, "the recovery folder holds {names:?}");
        self.bytes_of(&format!("/p/Recovery/{}", names[0]))
            .expect("the recovery copy")
    }

    /// The errors the queue holds for a task (the result's errors, where an upload failure's text goes).
    fn errors(&self, id: TaskId) -> Vec<String> {
        let view = self.composed.dispatcher.view();
        view.get::<TasksState>()
            .and_then(|s| s.queue.get(id).map(|t| t.errors.clone()))
            .unwrap_or_default()
    }

    /// Runs the intents a window returned, as the shell's logic phase does (a refused command is only logged there).
    fn run_intents(&mut self, intents: Vec<Intent>) {
        // Only commands matter here; windows are drawn by the test itself
        for intent in intents {
            // A command goes to the dispatcher
            if let Intent::Run(request) = intent {
                let _ = self.composed.dispatcher.dispatch(request);
            }
        }
    }

    /// Pumps the app (the frame hooks, the dispatcher, the task steps) until every task ended, at most `limit`; with
    /// `want_task` the loop also waits for the first task to appear.
    fn settle(&mut self, limit: Duration, want_task: bool) {
        let end = Instant::now() + limit;
        // One round per iteration: hooks, then the dispatcher's queue
        while Instant::now() < end {
            self.frame();
            self.composed.dispatcher.pump(256);
            let rows = self.rows();
            let ended = |r: &TaskRow| {
                matches!(
                    r.phase,
                    TaskPhase::Completed | TaskPhase::Failed | TaskPhase::Cancelled
                )
            };
            // Done when there is a task and all tasks ended (or no task is expected and none appeared yet: keep waiting)
            if (!rows.is_empty() || !want_task) && rows.iter().all(ended) && (want_task || rows.is_empty()) {
                // A little more pumping lets the upload's effects land
                std::thread::sleep(Duration::from_millis(30));
                self.composed.dispatcher.pump(256);
                // Everything ended
                return;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// The bytes of a file in the memory file system, `None` when it is not there.
    fn bytes_of(&self, path: &str) -> Option<Vec<u8>> {
        self.fs.read(Path::new(path)).ok()
    }

    /// The names of the files in a folder of the memory file system, sorted; empty when the folder is not there.
    fn names_in(&self, folder: &str) -> Vec<String> {
        let mut names: Vec<String> = self
            .fs
            .list(Path::new(folder))
            .unwrap_or_default()
            .into_iter()
            .map(|e| e.name)
            .collect();
        names.sort();
        names
    }

    /// The requests the host got on its upload route.
    fn uploads(&self) -> Vec<HttpRequest> {
        self.host
            .sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|r| r.method == "POST" && r.url == HOST_URL)
            .cloned()
            .collect()
    }
}

/// The first position of `needle` in `hay` at or after `from`.
fn find(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    hay.get(from..)?
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|at| at + from)
}

/// The file part of a multipart upload: its file name and its bytes (`None` when the body has no file part).
fn multipart_file(request: &HttpRequest) -> Option<(String, Vec<u8>)> {
    let body = &request.body;
    // The first line of the body is the boundary delimiter
    let line_end = find(body, b"\r\n", 0)?;
    let delimiter = body.get(..line_end)?.to_vec();
    let name = sx_e2e_client::service_hosts::multipart_file_name(body)?;
    // The file's bytes start after the blank line that ends the part's headers and stop before the next delimiter
    let header_at = find(body, b"filename=\"", 0)?;
    let start = find(body, b"\r\n\r\n", header_at)? + 4;
    let end = find(body, &[b"\r\n".as_slice(), delimiter.as_slice()].concat(), start)?;
    Some((name, body.get(start..end)?.to_vec()))
}

/// A picture of one grey value, as the app holds pixels.
fn grey(width: u32, height: u32, value: u8) -> RgbaImage {
    RgbaImage::new(width, height, vec![value; (width * height * 4) as usize]).unwrap()
}

/// What the host received decoded back to pixels: (size, every channel equal to `value`).
fn decoded_grey(bytes: &[u8]) -> (u32, u32, Option<u8>) {
    // The bytes must be a PNG picture
    assert!(
        bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "the uploaded file is not a PNG"
    );
    let image = decode_image(bytes, false).expect("the uploaded PNG decodes");
    let first = image.data().first().copied();
    // One value for every channel of every pixel, or none
    let uniform = first.filter(|v| image.data().iter().all(|c| c == v));
    (image.width(), image.height(), uniform)
}

/// The window a test draws and what the shell hands it each frame.
struct Rig<W: WindowContent> {
    window: W,
    theme: Theme,
    i18n: I18n,
    view: ReadView,
    intents: Intents,
}

impl<W: WindowContent> Rig<W> {
    /// One frame of the window, as the shell draws it.
    fn frame(&mut self, ui: &mut egui::Ui) {
        self.theme.apply(ui.ctx());
        sx_ui_kit::icons::install(ui.ctx());
        let mut cx = WindowCx {
            theme: &self.theme,
            view: &self.view,
            i18n: &self.i18n,
            intents: &mut self.intents,
        };
        self.window.show(ui, &mut cx);
    }
}

/// A harness drawing `window` the way the shell does, with the catalogs `feature` needs.
fn harness<W: WindowContent + 'static>(
    window: W,
    app: &App,
    feature: &str,
    catalog: &str,
) -> Harness<'static, Rig<W>> {
    let mut i18n = I18n::new();
    i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
    i18n.add_resource("en", feature, catalog).unwrap();
    let rig = Rig {
        window,
        theme: Theme::new(Mode::Dark, Accent::default_accent()),
        i18n,
        view: app.composed.dispatcher.view(),
        intents: Intents::default(),
    };
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_ui_state(|ui, rig: &mut Rig<W>| rig.frame(ui), rig);
    h.input_mut().focused = true;
    // The canvas asks for a frame after every input, so the harness runs a fixed number of frames
    h.run_steps(3);
    h
}

/// Clicks the widget with this id, lets the window answer, and runs what it asked for in the app.
fn click<W: WindowContent + 'static>(h: &mut Harness<'static, Rig<W>>, app: &mut App, id: &str) {
    h.get_by(|n| n.author_id() == Some(id)).click();
    // A few frames: the click, the window's reaction, the intents it returns
    for _ in 0..4 {
        h.run_steps(1);
        let intents = h.state_mut().intents.drain();
        app.run_intents(intents);
    }
}

/// The editor window over the app's real hub and the desktop's real editor services, showing a 40 x 30 picture.
fn open_editor(app: &App) -> Harness<'static, Rig<EditorWindow>> {
    // The services and the host exactly as `lib.rs:367-380` builds them
    let services = Arc::new(DesktopEditorServices::new(
        Arc::clone(&app.composed.pipeline),
        app.composed.pin.clone(),
        PathBuf::from("/docs"),
        Arc::new(Logger::new(None)),
        app.composed.editor_uploads.clone(),
        Arc::clone(&app.composed.toolbar.print),
    ));
    let host = editor_host(&app.composed.platform, services);
    let background = Arc::new(DesktopBackground::new(
        app.composed.platform.clone(),
        Arc::clone(&host),
    ));
    let hub = app.composed.editor.clone();
    hub.open(SessionRequest {
        image: Some(grey(40, 30, 200)),
        ..SessionRequest::default()
    });
    let window = EditorWindow::connected(false, hub, host, background);
    harness(window, app, "editor", sx_feature_editor::EDITOR_EN)
}

/// The Image effects window as a tool on `/pics/in.png` (30 x 20, grey 120) with one preset that has no effect; the staged
/// result goes to the memory file system.
fn open_effects(app: &mut App) -> Harness<'static, Rig<EffectsWindow>> {
    let source = encode_png(&grey(30, 20, 120), &PngOptions::default())
        .unwrap()
        .bytes
        .unwrap();
    app.fs.seed(Path::new("/pics/in.png"), &source);
    // The host exactly as `effects_host::install_effects_window` builds it
    let fs: Arc<dyn FileSystem> = Arc::new(app.fs.clone());
    let host = PlatformHost::new(
        EffectsFiles::new(Arc::clone(&fs), "/p/ImageEffects"),
        fs,
        Arc::new(ScriptedDialogs::new()),
        Arc::new(RecordingClipboard::new()),
        Arc::new(RecordingLauncher::new()),
        "/tmp-fx",
    );
    // The job `ImageEffects` with a file opens the tool on that picture
    app.composed
        .dispatcher
        .dispatch(Request::new("effects.open", Origin::Ui).params(json!({ "file": "/pics/in.png" })))
        .expect("open the tool");
    let loader = Arc::new(|_: &ReadView| (Some(json!([{ "Name": "Empty", "Effects": [] }])), Some(0)));
    harness(
        EffectsWindow::new(Arc::new(host), loader),
        app,
        "effects",
        EFFECTS_EN,
    )
}

/// A capture of a 40 x 30 picture that only uploads, started as a job does: the rig's control for everything below.
fn upload_capture(app: &mut App, flags: AfterCaptureTasks) {
    app.composed.pipeline.put_image(TaskId(1), grey(40, 30, 200));
    app.composed
        .dispatcher
        .dispatch(Request::new("tasks.start_image", Origin::Control).params(json!({
            "task": 1, "blob": 0, "afterCapture": flags.bits(),
        })))
        .expect("start the task");
}

/// Covers: [F-UP-05]
/// Control (green today, proves the rig): a capture whose only after-capture job is the upload reaches the host as a PNG file
/// of the picture, the link is copied (after-upload job) and nothing is saved to the Screenshots folder.
#[test]
fn control_an_upload_only_capture_reaches_the_host_and_copies_the_link() {
    // 1. The host is the image destination; the capture asks only for the upload
    let mut app = start("SaveImageToFile, UploadImageToHost");
    upload_capture(&mut app, AfterCaptureTasks::UPLOAD_IMAGE_TO_HOST);
    app.settle(Duration::from_secs(10), true);
    // 2. One request, a PNG file part of the 40 x 30 picture
    let uploads = app.uploads();
    assert_eq!(uploads.len(), 1, "requests: {uploads:?}");
    let (name, bytes) = multipart_file(&uploads[0]).expect("a file part");
    assert!(name.ends_with(".png"), "the uploaded file is `{name}`");
    assert_eq!(decoded_grey(&bytes), (40, 30, Some(200)));
    // 3. The task is completed with the host's link, the link is on the clipboard, no screenshot was saved
    let rows = app.rows();
    assert_eq!(rows.len(), 1);
    assert_eq!(
        (rows[0].phase, rows[0].url.as_deref()),
        (TaskPhase::Completed, Some(LINK))
    );
    assert_eq!(app.clipboard.read_text().unwrap(), Some(LINK.to_owned()));
    assert_eq!(app.names_in("/p/Screenshots"), Vec::<String>::new());
}

/// Covers: [F-UP-05] [FS-06-07]
/// Control (green today, proves the failure expectations of the red test below): a host that answers 500 fails the task with
/// the host's error text and the picture stays in the recovery folder (nothing else saved it).
#[test]
fn control_a_failing_upload_fails_the_task_with_the_host_error_and_keeps_the_picture() {
    // 1. The host answers 500
    let mut app = start("SaveImageToFile, UploadImageToHost");
    *app.host.failing.lock().unwrap() = true;
    upload_capture(&mut app, AfterCaptureTasks::UPLOAD_IMAGE_TO_HOST);
    app.settle(Duration::from_secs(10), true);
    // 2. The task failed with the host's error text, once, and no link was copied
    assert_eq!(app.uploads().len(), 1);
    let rows = app.rows();
    assert_eq!(rows.len(), 1);
    assert_eq!(
        (rows[0].phase, app.errors(rows[0].id)),
        (TaskPhase::Failed, vec![HTTP_500.to_owned()])
    );
    assert_eq!(app.clipboard.read_text().unwrap(), None);
    // 3. The picture is kept: the recovery copy is the PNG of the capture
    let kept = app.recovery_copy();
    assert_eq!(decoded_grey(&kept), (40, 30, Some(200)));
}

/// Covers: [F-ED-02] [F-UP-05]
/// Bug (BUG-08): `DesktopEditorServices::upload` only wrote a log line ("upload workflow not available"), so the editor's
/// Upload button did nothing.
/// Spec (`index.ts:1182`, `UploadManager.cs:389-405`): one image task with only the upload as after-capture job: the host gets
/// the editor's picture as a PNG file, the after-upload job (copy the link) runs, and the default `SaveImageToFile` does not.
#[test]
fn the_editor_upload_starts_one_upload_only_image_task_that_sends_the_picture_to_the_host() {
    // 1. The default after-capture job saves AND uploads; the editor's upload must do only the upload
    let mut app = start("SaveImageToFile, UploadImageToHost");
    let mut h = open_editor(&app);
    // 2. The user presses Upload in the bottom bar
    click(&mut h, &mut app, "bb-upload");
    app.settle(Duration::from_secs(10), true);
    // 3. One request reached the host: the PNG of the 40 x 30 picture, in a file named `.png`
    let uploads = app.uploads();
    assert_eq!(
        uploads.len(),
        1,
        "requests to the host: {uploads:?}; tasks: {:?}",
        app.rows()
    );
    let (name, bytes) = multipart_file(&uploads[0]).expect("a file part");
    assert!(name.ends_with(".png"), "the uploaded file is `{name}`");
    assert_eq!(decoded_grey(&bytes), (40, 30, Some(200)));
    // 4. Exactly one task: an image task that completed with the host's link; the link was copied
    let rows = app.rows();
    assert_eq!(rows.len(), 1, "tasks: {rows:?}");
    assert_eq!(
        (rows[0].data_type.as_str(), rows[0].phase, rows[0].url.as_deref()),
        ("image", TaskPhase::Completed, Some(LINK))
    );
    assert_eq!(app.clipboard.read_text().unwrap(), Some(LINK.to_owned()));
    // 5. Only the upload: the picture was not saved to the Screenshots folder
    assert_eq!(app.names_in("/p/Screenshots"), Vec::<String>::new());
}

/// Covers: [F-ED-02] [F-UP-05] [FS-06-07]
/// Bug (BUG-08): see above. Failure path (spec: persist-recovery X2, §11.4): the host answers 500, the task fails with the
/// host's error text, the picture is kept in the recovery folder, and the editor still holds the picture.
#[test]
fn a_failing_editor_upload_fails_the_task_with_the_host_error_and_keeps_the_picture() {
    // 1. The host answers 500
    let mut app = start("SaveImageToFile, UploadImageToHost");
    *app.host.failing.lock().unwrap() = true;
    let mut h = open_editor(&app);
    // 2. The user presses Upload
    click(&mut h, &mut app, "bb-upload");
    app.settle(Duration::from_secs(10), true);
    // 3. The host was asked once and the task failed with its error
    assert_eq!(app.uploads().len(), 1, "tasks: {:?}", app.rows());
    let rows = app.rows();
    assert_eq!(rows.len(), 1, "tasks: {rows:?}");
    assert_eq!(
        (rows[0].phase, app.errors(rows[0].id)),
        (TaskPhase::Failed, vec![HTTP_500.to_owned()])
    );
    // 4. The picture is kept in the recovery folder, and the editor window still has it
    let kept = app.recovery_copy();
    assert_eq!(decoded_grey(&kept), (40, 30, Some(200)));
    let source = h
        .state_mut()
        .window
        .state_mut()
        .core
        .source_image()
        .map(|i| (i.width(), i.height()));
    assert_eq!(source, Some((40, 30)));
}

/// Covers: [F-FX-03] [F-UP-05]
/// Bug (BUG-09, if real): the Image effects window stages its result and starts `tasks.start_file` on it, a file task that
/// follows the pipeline's own flags, not the default task settings' after-capture job.
/// Spec (`index.ts:1185`, `TaskHelpers.cs:1611`): Upload image runs a normal image task with the default task settings; with
/// `UploadImageToHost` in the after-capture job the host receives the effected picture as a `.png` file.
#[test]
fn the_effects_upload_sends_the_effected_picture_to_the_host_as_a_png() {
    // 1. The default after-capture job uploads
    let mut app = start("SaveImageToFile, UploadImageToHost");
    let mut h = open_effects(&mut app);
    // 2. The user presses Upload image
    click(&mut h, &mut app, "s-fx-upload");
    app.settle(Duration::from_secs(10), true);
    // 3. The host received the 30 x 20 picture as a PNG file
    let uploads = app.uploads();
    assert_eq!(
        uploads.len(),
        1,
        "requests to the host: {uploads:?}; tasks: {:?}",
        app.rows()
    );
    let (name, bytes) = multipart_file(&uploads[0]).expect("a file part");
    assert!(name.ends_with(".png"), "the uploaded file is `{name}`");
    assert_eq!(decoded_grey(&bytes), (30, 20, Some(120)));
}
