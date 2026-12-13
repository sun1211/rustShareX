//! R-04: the after-capture window's Destinations tab lists the destinations of the real upload engine and the chosen one gets
//! the upload of that run only.
//!
//! Spec (`docs/flow/06-image-task-pipeline.md` section 1): the after-capture window offers "toggle after-capture tasks ...,
//! after-upload tasks, and destination choice for this run". Card R-04 of `docs/plan/v3/08-task-cards.md`: "the list equals
//! the before-upload window's list; choose another destination and Continue -> the mock host of THAT destination gets the
//! upload; the next capture uses the saved default again; no choice -> default". `$TS` `upload-service.ts` `withDestinationId`:
//! a `file:Name` choice for a picture sends it through "File uploader" with that file host.
//!
//! The rows of the card that need no engine (the payload, an absent upload feature) are in
//! `features/domain/tasks/tests/after_capture_destinations.rs`, over a scripted `UploadPort`; this file is the same card on
//! the app's own `DesktopUploads` and upload engine, so a mapping from the window's id to a real destination is checked too.
//!
//! The tests drive the real app path: `compose`, `settings.set` for two custom uploaders (two mock hosts: the image host is
//! the default destination, the second one is the file destination), a capture through `tasks.start_image`, the task queue
//! and the window's answer through `tasks.answer`. Only the OS is fake: the file system (in memory), the secret store and the
//! HTTP client (`HostHttp`, which records every request by URL and answers like a host).
//! Covers: [F-PIPE-02] [FS-06-02]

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
use sx_feature_tasks::{AwaitKind, TaskState, TasksState};
use sx_kernel::Request;
use sx_kernel::runtime::{Runtime, RuntimeConfig};
use sx_kernel::scheduler::SystemClock;
use sx_platform::bundle::Platform;
use sx_platform::error::PlatformResult;
use sx_platform::fake::{FakePaths, MemoryFileSystem, MemorySecureStore};
use sx_platform::net::{HttpClient, HttpOptions, HttpRequest, HttpResponse};
use sx_raster::RgbaImage;

/// The personal folder of the app under test (in the memory file system).
const PERSONAL: &str = "/p";
/// The default image destination: the first custom uploader.
const IMAGE_HOST: &str = "http://image-host.test/upload";
/// The second custom uploader, the file destination.
const FILE_HOST: &str = "http://file-host.test/upload";

/// The two hosts: records every request and answers with a link named after the host that got it.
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
            body: json!({ "link": format!("{}/f/1", request.url) })
                .to_string()
                .into_bytes(),
            url: request.url.clone(),
            ..HttpResponse::default()
        })
    }
}

/// The app as one run of it.
struct App {
    composed: Composed,
    hook: FrameHook,
    host: HostHttp,
}

/// A custom uploader that posts the file to `url`.
fn uploader(name: &str, url: &str) -> Value {
    json!({
        "Version": "20.0.0", "Name": name, "DestinationType": "ImageUploader, FileUploader",
        "RequestMethod": "POST", "RequestURL": url, "Body": "MultipartFormData",
        "FileFormName": "file", "URL": "{json:link}"
    })
}

/// Starts the app the way `main` does: compose, load the settings, two custom uploaders, no warnings, one try.
fn start() -> App {
    let fs = MemoryFileSystem::new();
    let host = HostHttp::default();
    let mut platform = Platform::unsupported(Arc::new(fs.clone()), Arc::new(FakePaths::new("/p-root")));
    // The settings save splits secrets off first, so a secret store must exist
    platform.secure_store = Arc::new(MemorySecureStore::new());
    platform.http = Arc::new(host.clone());
    let mut composed = compose(platform, Path::new(PERSONAL), &|_| None).expect("compose");
    // The runtime the shell attaches in `Shell::new`
    let runtime = Runtime::new(RuntimeConfig::default(), Arc::new(SystemClock::new()), None)
        .expect("start the runtime");
    composed.dispatcher.attach_runtime(runtime);
    composed
        .dispatcher
        .dispatch(Request::new("settings.load", Origin::Launch).params(json!({})))
        .expect("load");
    // The same hook `lib.rs` installs: the settings document reaches the pipeline and the upload engine
    let http = Arc::new(ProxiedHttp::new(Arc::clone(&composed.platform.http)));
    let hook = frame_hook(
        Arc::clone(&composed.pipeline),
        PathBuf::from(PERSONAL),
        http,
        Box::new(|_| {}),
    );
    let mut app = App { composed, hook, host };
    // Uploader 0 is the image destination, uploader 1 the file destination ("File uploader" redirects to it)
    app.set(
        "uploaders",
        "CustomUploadersList",
        json!([
            uploader("Image host", IMAGE_HOST),
            uploader("File host", FILE_HOST)
        ]),
    );
    app.set("uploaders", "CustomImageUploaderSelected", json!(0));
    app.set("uploaders", "CustomFileUploaderSelected", json!(1));
    // The user's settings: the image host is the default, no warnings, one try per upload
    for (path, value) in [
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

    /// The task as the queue holds it: its state and its payload.
    fn task(&self, id: u64) -> Option<(TaskState, Value)> {
        self.composed
            .dispatcher
            .view()
            .get::<TasksState>()
            .and_then(|s| s.queue.get(TaskId(id)).map(|t| (t.state, t.payload.clone())))
    }

    /// Pumps the app (hook, dispatcher) until the state of task `id` satisfies `done`, 10 s at most.
    fn wait(&mut self, id: u64, what: &str, done: impl Fn(&TaskState) -> bool) {
        let end = Instant::now() + Duration::from_secs(10);
        // One round per pass: the hook, then the dispatcher's queue
        while !self.task(id).is_some_and(|(state, _)| done(&state)) {
            assert!(
                Instant::now() < end,
                "timed out waiting for {what}: {:?}",
                self.task(id)
            );
            (self.hook)(&mut self.composed.dispatcher);
            self.composed.dispatcher.pump(256);
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Captures a 40 x 30 picture with `flags` and waits until the task asks `window`; returns the window's dialog.
    fn capture_until(&mut self, id: u64, flags: AfterCaptureTasks, window: AwaitKind) -> Value {
        self.composed.pipeline.put_image(
            TaskId(id),
            RgbaImage::new(40, 30, vec![200; 40 * 30 * 4]).unwrap(),
        );
        self.composed
            .dispatcher
            .dispatch(Request::new("tasks.start_image", Origin::Control).params(json!({
                "task": id, "blob": 0, "afterCapture": flags.bits(),
            })))
            .expect("start the task");
        self.wait(id, "the window", |s| *s == TaskState::AwaitingUser(window));
        self.task(id).unwrap().1["dialog"].clone()
    }

    /// Answers the after-capture window of task `id` with `destination` and waits until the task completed.
    fn continue_with(&mut self, id: u64, destination: Value) {
        let choice = json!({
            "fileName": "shot.png", "afterCapture": "UploadImageToHost", "afterUpload": "None", "destination": destination,
        })
        .to_string();
        self.composed
            .dispatcher
            .dispatch(Request::new("tasks.answer", Origin::Control).params(json!({
                "task": id, "decision": { "choice": choice },
            })))
            .unwrap();
        self.wait(id, "the task to complete", |s| *s == TaskState::Completed);
    }

    /// How many uploads each host got: (image host, file host).
    fn uploads(&self) -> (usize, usize) {
        let sent = self.host.sent.lock().unwrap_or_else(PoisonError::into_inner);
        let to = |url: &str| sent.iter().filter(|r| r.method == "POST" && r.url == url).count();
        (to(IMAGE_HOST), to(FILE_HOST))
    }
}

/// The flags of a capture that asks the after-capture window and uploads.
const WINDOW_AND_UPLOAD: AfterCaptureTasks =
    AfterCaptureTasks::SHOW_AFTER_CAPTURE_WINDOW.union(AfterCaptureTasks::UPLOAD_IMAGE_TO_HOST);

/// Covers: [F-PIPE-02] [FS-06-02] R-04 row "the list equals the before-upload window's list"
#[test]
fn the_destinations_tab_lists_what_the_before_upload_window_lists_and_names_the_default() {
    let mut app = start();
    // 1. The after-capture window of an upload capture lists exactly the hosts that need no credentials, in the order of
    // `$TS` `registry.ts` (image hosts, then file hosts), with the two custom uploaders of this app named after their entries
    // ("Image host", "File host"), as `listDestinationChoices` keeps only the definitions whose `checkConfig` passes
    let window = app.capture_until(1, WINDOW_AND_UPLOAD, AwaitKind::AfterCapture);
    let expected = json!([
        { "id": "image:Imgur", "host": "Imgur", "customName": null },
        { "id": "image:Vgyme", "host": "vgy.me", "customName": null },
        { "id": "image:CustomImageUploader", "host": "CustomImageUploader", "customName": "Image host" },
        { "id": "file:SendSpace", "host": "SendSpace", "customName": null },
        { "id": "file:ImgFish", "host": "img.fish", "customName": null },
        { "id": "file:Uguu", "host": "Uguu", "customName": null },
        { "id": "file:Transfersh", "host": "transfer.sh", "customName": null },
        { "id": "file:CustomFileUploader", "host": "CustomFileUploader", "customName": "File host" },
    ]);
    assert_eq!(window["destinations"], expected);
    // 2. The preselected one is the saved default
    assert_eq!(window["currentDestination"], json!("image:CustomImageUploader"));
    // 3. The before-upload window of the same app lists exactly the same: a capture without a window of its own follows the
    // document's default after-capture tasks, which now ask for it
    app.set(
        "application",
        "DefaultTaskSettings.AfterCaptureJob",
        json!("ShowBeforeUploadWindow, UploadImageToHost"),
    );
    let before = app.capture_until(
        2,
        AfterCaptureTasks::UPLOAD_IMAGE_TO_HOST,
        AwaitKind::BeforeUpload,
    );
    assert_eq!(before["destinations"], window["destinations"]);
    // Nothing was sent while the windows waited
    assert_eq!(app.uploads(), (0, 0));
}

/// Covers: [F-PIPE-02] [FS-06-02] R-04 rows "choose another destination and Continue -> the mock host of THAT destination gets
/// the upload", "the next capture uses the saved default again", "no choice -> default"
#[test]
fn the_chosen_host_gets_the_upload_and_the_next_capture_uses_the_default_again() {
    let mut app = start();
    // 1. The user picks the file host in the window: only the file host gets the upload
    app.capture_until(1, WINDOW_AND_UPLOAD, AwaitKind::AfterCapture);
    app.continue_with(1, json!("file:CustomFileUploader"));
    assert_eq!(app.uploads(), (0, 1), "the chosen host gets the upload");
    // 2. The next capture, answered without a choice, goes to the saved default (the image host)
    app.capture_until(2, WINDOW_AND_UPLOAD, AwaitKind::AfterCapture);
    app.continue_with(2, Value::Null);
    assert_eq!(app.uploads(), (1, 1), "no choice means the default host");
    // 3. The window of that next capture still names the saved default as the current one
    let third = app.capture_until(3, WINDOW_AND_UPLOAD, AwaitKind::AfterCapture);
    assert_eq!(third["currentDestination"], json!("image:CustomImageUploader"));
    // 4. Picking the host that already is the default changes nothing
    app.continue_with(3, json!("image:CustomImageUploader"));
    assert_eq!(app.uploads(), (2, 1));
}
