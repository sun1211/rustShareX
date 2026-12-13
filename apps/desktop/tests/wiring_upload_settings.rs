//! R-18: an upload to a destination that is not set up opens that destination's settings.
//!
//! Spec (`docs/flow/08-upload.md` section 6): "result with error "<service> configuration is invalid or missing. Please check
//! destination settings" and open the destination settings window at that service." The task's error text is the original's
//! (`$TS` `upload-service.ts`: "{label} configuration is invalid or missing. Please check Destination settings window to
//! configure it."). Card R-18 of `docs/plan/v3/08-task-cards.md`: "upload to Imgur user account without login -> task failed
//! with the exact text AND window open on Imgur; configured destination -> no window; two failures in a row -> one window on
//! the last service; unknown id -> window on its first page".
//!
//! Bug: `DesktopUploads` did not define `UploadPort::open_settings`, so the default (nothing) ran and the window never opened.
//!
//! The tests drive the real app path: `compose`, `settings.set` for the destination, a capture through `tasks.start_image`,
//! the task queue and the upload engine (its settings check decides "not set up"), then the REAL frame hooks of the app (the
//! runtime-settings hook and `upload_host::settings_hook` over the composed `upload_settings` queue, never a copy of the hook)
//! and the REAL `DestinationSettingsWindow` drawn in a kittest harness over the app's own view. Only the OS is fake: the file
//! system (in memory), the secret store and the HTTP client (`HostHttp`, which records every request: a destination that is not
//! set up must send none). "The window is open" is what the shell decides: the window content asks to open (`wants_open`) when
//! the store holds a request it has not followed, and the page it shows is the one the request names.
//!
//! NOT COVERED here: that `lib.rs` installs `settings_hook` into the app's own frame hook list. That list is built inside the
//! eframe creation callback (`lib.rs` `show`), which needs a window, so no test can read it; the E2E case
//! `an_upload_to_a_destination_that_is_not_set_up_opens_its_settings_page` (`tests/e2e/uploads.rs`) covers it in the real app.
//! Covers: [F-UP-06] [FS-08-06]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};
use sharex_desktop::app::FrameHook;
use sharex_desktop::compose::{Composed, compose};
use sharex_desktop::runtime_settings::frame_hook;
use sharex_desktop::upload_host::{ProxiedHttp, settings_hook};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use sx_contracts::flags::AfterCaptureTasks;
use sx_contracts::ids::TaskId;
use sx_contracts::origin::Origin;
use sx_feature_tasks::{TaskState, TasksState};
use sx_feature_upload::UploadState;
use sx_feature_upload::ui::DestinationSettingsWindow;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_kernel::runtime::{Runtime, RuntimeConfig};
use sx_kernel::scheduler::SystemClock;
use sx_kernel::{ReadView, Request};
use sx_platform::bundle::Platform;
use sx_platform::error::PlatformResult;
use sx_platform::fake::{FakePaths, MemoryFileSystem, MemorySecureStore};
use sx_platform::net::{HttpClient, HttpOptions, HttpRequest, HttpResponse};
use sx_raster::RgbaImage;
use sx_shell::intents::Intents;
use sx_shell::windows::{WindowContent, WindowCx};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// The personal folder of the app under test (in the memory file system).
const PERSONAL: &str = "/p";
/// Where the custom image host receives the upload.
const HOST_URL: &str = "http://host.test/upload";
/// The error of an upload to an incomplete destination: the original's text, with the destination's name.
fn not_set_up(service: &str) -> String {
    format!(
        "{service} configuration is invalid or missing. Please check Destination settings window to configure it."
    )
}

/// The custom image host: records every request and answers with a link.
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
            body: json!({ "link": "http://host.test/i/shot.png" })
                .to_string()
                .into_bytes(),
            url: request.url.clone(),
            ..HttpResponse::default()
        })
    }
}

/// The app as one run of it, with the app's own hooks installed.
struct App {
    composed: Composed,
    /// The runtime-settings hook: the settings document reaches the pipeline and the upload engine.
    settings: FrameHook,
    /// The hook under test: the destination settings window follows the uploads' requests.
    settings_requests: FrameHook,
    host: HostHttp,
    next_task: u64,
}

/// Starts the app the way `main` does: compose, load the settings, upload-only capture with no warnings.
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
    // The same two hooks `lib.rs` installs for this: the runtime settings and the upload settings requests
    let http = Arc::new(ProxiedHttp::new(Arc::clone(&composed.platform.http)));
    let settings = frame_hook(
        Arc::clone(&composed.pipeline),
        PathBuf::from(PERSONAL),
        http,
        Box::new(|_| {}),
    );
    let settings_requests = settings_hook(composed.upload_settings.clone());
    let mut app = App {
        composed,
        settings,
        settings_requests,
        host,
        next_task: 0,
    };
    // The custom uploader of the document points at the mock host; no warnings, one try, upload only
    let uploader = json!({
        "Version": "20.0.0", "Name": "Image host", "DestinationType": "ImageUploader, FileUploader",
        "RequestMethod": "POST", "RequestURL": HOST_URL, "Body": "MultipartFormData",
        "FileFormName": "file", "URL": "{json:link}"
    });
    app.set("uploaders", "CustomUploadersList", json!([uploader]));
    app.set("uploaders", "CustomImageUploaderSelected", json!(0));
    // The Imgur page is the first page of the window, so the cases that need to tell pages apart use Flickr beside it
    for (path, value) in [
        ("ShowLargeFileSizeWarning", json!(0)),
        ("ShowMultiUploadWarning", json!(false)),
        ("DisableUpload", json!(false)),
        ("MaxUploadFailRetry", json!(0)),
        ("DefaultTaskSettings.AfterCaptureJob", json!("UploadImageToHost")),
        ("DefaultTaskSettings.AfterUploadJob", json!("None")),
    ] {
        app.set("application", path, value);
    }
    app.sync();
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

    /// Lets the settings document reach the pipeline (what the app does every frame).
    fn sync(&mut self) {
        (self.settings)(&mut self.composed.dispatcher);
    }

    /// The frame of the app that opens the destination settings window for what uploads asked.
    fn open_requested_settings(&mut self) {
        (self.settings_requests)(&mut self.composed.dispatcher);
    }

    /// Captures a 40 x 30 picture that only uploads, to image destination `destination`; returns the task id once it ended.
    /// The app's frame that opens the settings window does NOT run here, so the cases decide when it does.
    fn upload_to(&mut self, destination: &str) -> TaskId {
        self.set(
            "application",
            "DefaultTaskSettings.ImageDestination",
            json!(destination),
        );
        self.sync();
        self.next_task += 1;
        let id = TaskId(self.next_task);
        self.composed
            .pipeline
            .put_image(id, RgbaImage::new(40, 30, vec![200; 40 * 30 * 4]).unwrap());
        self.composed
            .dispatcher
            .dispatch(Request::new("tasks.start_image", Origin::Control).params(json!({
                "task": id.0, "blob": 0, "afterCapture": AfterCaptureTasks::UPLOAD_IMAGE_TO_HOST.bits(),
            })))
            .expect("start the task");
        let end = Instant::now() + Duration::from_secs(10);
        // Pump the queue until the task reached an end state
        while !matches!(
            self.state_of(id),
            Some(TaskState::Completed | TaskState::Failed(_) | TaskState::Stopped)
        ) {
            assert!(Instant::now() < end, "task {} did not end", id.0);
            self.composed.dispatcher.pump(256);
            std::thread::sleep(Duration::from_millis(2));
        }
        // The task's last effects (the destination's refusal reaches the queue before the end state, but be sure)
        self.composed.dispatcher.pump(256);
        id
    }

    fn state_of(&self, id: TaskId) -> Option<TaskState> {
        self.composed
            .dispatcher
            .view()
            .get::<TasksState>()
            .and_then(|s| s.queue.get(id).map(|t| t.state))
    }

    /// The errors the queue holds for a task.
    fn errors(&self, id: TaskId) -> Vec<String> {
        self.composed
            .dispatcher
            .view()
            .get::<TasksState>()
            .and_then(|s| s.queue.get(id).map(|t| t.errors.clone()))
            .unwrap_or_default()
    }

    /// The request to open the destination settings window the store holds: its number and the page it names.
    fn nav(&self) -> Option<(u64, String)> {
        self.composed
            .dispatcher
            .view()
            .get::<UploadState>()
            .and_then(|s| s.dest_nav.as_ref().map(|n| (n.seq, n.page.clone())))
    }

    /// The requests the custom host got.
    fn host_requests(&self) -> usize {
        self.host
            .sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }
}

/// The destination settings window and what the shell hands it each frame.
struct Shown {
    window: DestinationSettingsWindow,
    view: ReadView,
    theme: Theme,
    i18n: I18n,
    intents: Intents,
}

/// The real window as the shell holds it before its first frame, over the app's view as it is now.
fn shown(app: &App) -> Shown {
    // The texts of the window: the kernel's and the upload feature's
    let mut i18n = I18n::new();
    i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
    i18n.add_resource("en", "upload", sx_feature_upload::UPLOAD_EN)
        .unwrap();
    Shown {
        window: DestinationSettingsWindow::default(),
        view: app.composed.dispatcher.view(),
        theme: Theme::new(Mode::Dark, Accent::default_accent()),
        i18n,
        intents: Intents::default(),
    }
}

/// Draws `shown` in a harness the way the shell draws a window; `view` follows the app through [`draw`].
fn harness(shown: Shown) -> Harness<'static, Shown> {
    // The window content is drawn by its own `show`, with the context the shell hands every window
    Harness::builder()
        .with_size(egui::vec2(1100.0, 760.0))
        .build_ui_state(
            |ui, s: &mut Shown| {
                s.theme.apply(ui.ctx());
                sx_ui_kit::icons::install(ui.ctx());
                let mut cx = WindowCx {
                    theme: &s.theme,
                    view: &s.view,
                    i18n: &s.i18n,
                    intents: &mut s.intents,
                };
                s.window.show(ui, &mut cx);
            },
            shown,
        )
}

impl Shown {
    /// Whether the store asks the window to open (a request it has not followed yet).
    fn wants_open(&self) -> Option<bool> {
        self.window.wants_open(&self.view)
    }
}

/// Draws the window over the app's current view for a few frames (it follows the request on the first).
fn draw(h: &mut Harness<'static, Shown>, app: &App) {
    h.state_mut().view = app.composed.dispatcher.view();
    h.step();
    h.step();
    h.step();
}

/// Whether the cards of the page `page` are on screen: the window names them `s-dest-card-<page>-...` (the navigation tree
/// lists every page, so only a card tells which page the window shows).
fn shows_page(h: &Harness<'static, Shown>, page: &str) -> bool {
    let prefix = format!("s-dest-card-{page}-");
    h.query_all_by(|n| n.author_id().is_some_and(|id| id.starts_with(&prefix)))
        .next()
        .is_some()
}

/// Covers: [F-UP-06] [FS-08-06] R-18 row "upload to Imgur user account without login -> task failed with the exact text AND
/// window open on Imgur"
#[test]
fn an_upload_to_imgur_without_a_login_fails_with_the_text_and_opens_the_imgur_page() {
    let mut app = start();
    // 1. The Imgur user account has no login (no token): the destination is not set up
    app.set("uploaders", "ImgurAccountType", json!("User"));
    let id = app.upload_to("Imgur");
    // 2. The task failed with the original's text, and nothing was sent to any host
    assert!(
        matches!(app.state_of(id), Some(TaskState::Failed(_))),
        "{:?}",
        app.state_of(id)
    );
    assert_eq!(app.errors(id), vec![not_set_up("Imgur")]);
    assert_eq!(
        app.host_requests(),
        0,
        "a destination that is not set up sends nothing"
    );
    // 3. Before the app's frame nothing is open; after it the store holds one request, for the Imgur page
    assert_eq!(app.nav(), None);
    app.open_requested_settings();
    assert_eq!(app.nav(), Some((1, "imgur".to_owned())));
    // 4. The shell opens the real window on it: it asks to open and shows the Imgur page
    let before = shown(&app);
    assert_eq!(before.wants_open(), Some(true));
    let mut h = harness(before);
    draw(&mut h, &app);
    assert!(shows_page(&h, "imgur"), "the window shows the Imgur page");
}

/// Covers: [F-UP-06] [FS-08-06] R-18 row "configured destination -> no window"
#[test]
fn an_upload_to_a_configured_destination_opens_no_window() {
    let mut app = start();
    // The custom image host is complete: the upload goes out and the task completes
    let id = app.upload_to("CustomImageUploader");
    assert_eq!(
        app.state_of(id),
        Some(TaskState::Completed),
        "errors: {:?}",
        app.errors(id)
    );
    assert_eq!(app.host_requests(), 1);
    // The app's frame has nothing to open
    app.open_requested_settings();
    assert_eq!(app.nav(), None);
    assert_eq!(shown(&app).wants_open(), None);
}

/// Covers: [F-UP-06] [FS-08-06] R-18 row "two failures in a row -> one window on the last service"
#[test]
fn two_failures_in_a_row_show_one_window_on_the_last_service() {
    let mut app = start();
    app.set("uploaders", "ImgurAccountType", json!("User"));
    // 1. Two uploads fail before the app's next frame: Imgur first, Flickr (no account either) last
    let first = app.upload_to("Imgur");
    let second = app.upload_to("Flickr");
    assert_eq!(app.errors(first), vec![not_set_up("Imgur")]);
    assert_eq!(app.errors(second), vec![not_set_up("Flickr")]);
    // 2. The frame sends ONE request, for the last service (the counter shows exactly one request was made)
    app.open_requested_settings();
    assert_eq!(app.nav(), Some((1, "flickr".to_owned())));
    // 3. The window opens once, on Flickr
    let before = shown(&app);
    assert_eq!(before.wants_open(), Some(true));
    let mut h = harness(before);
    draw(&mut h, &app);
    assert!(shows_page(&h, "flickr"), "the window shows the Flickr page");
    assert!(!shows_page(&h, "imgur"), "the Imgur page is not shown");
    // 4. A failure that comes later, with the window already open, moves the same window to its service
    let third = app.upload_to("Imgur");
    assert_eq!(app.errors(third), vec![not_set_up("Imgur")]);
    app.open_requested_settings();
    assert_eq!(app.nav(), Some((2, "imgur".to_owned())));
    draw(&mut h, &app);
    assert!(
        shows_page(&h, "imgur"),
        "the open window changed to the Imgur page"
    );
    assert!(!shows_page(&h, "flickr"));
    // 5. A frame with nothing new asks for nothing more
    app.open_requested_settings();
    assert_eq!(app.nav(), Some((2, "imgur".to_owned())));
}

/// Covers: [F-UP-06] [FS-08-06] R-18 row "unknown id -> window on its first page"
#[test]
fn a_destination_without_a_page_opens_the_window_on_its_first_page() {
    let mut app = start();
    // 1. The custom uploader is the image destination but none is defined: not set up, and it has no page of its own
    app.set("uploaders", "CustomUploadersList", json!([]));
    let id = app.upload_to("CustomImageUploader");
    assert!(
        matches!(app.state_of(id), Some(TaskState::Failed(_))),
        "{:?}",
        app.state_of(id)
    );
    assert_eq!(app.errors(id), vec![not_set_up("CustomImageUploader")]);
    // 2. The request names no page; the window opens on its first page (Imgur, the first of the image hosts)
    app.open_requested_settings();
    assert_eq!(app.nav(), Some((1, String::new())));
    let before = shown(&app);
    assert_eq!(before.wants_open(), Some(true));
    let mut h = harness(before);
    draw(&mut h, &app);
    assert!(shows_page(&h, "imgur"), "the window shows its first page");
}
