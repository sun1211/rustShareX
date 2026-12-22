//! Shared doubles for the capture tests: the fixture screen with a recording wrapper, a scripted overlay, shell and
//! settle waits, all writing to one ordered log. The thing under test (`CaptureFlow`) is always the real one.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, dead_code)]

use serde_json::{Value, json};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use sx_contracts::cancel::{Cancel, CancelToken};
use sx_contracts::image::RgbaImage;
use sx_feature_capture::overlay::layout::OverlaySpec;
use sx_feature_capture::{
    CaptureAdapters, CaptureFlow, CaptureKind, CaptureOptions, CaptureSettings, CaptureShell, DesktopIcons,
    Message, Outcome, RegionSelector, Restore, SelectRequest, Selection, Settle, WindowActivator,
};
use sx_geometry::{Physical, Point, Rect};
use sx_platform::capture::{
    CaptureSupport, CapturedFrame, CursorSnapshot, DisplayCaptureRequest, ScreenCapturer,
    WindowCaptureRequest,
};
use sx_platform::error::{PlatformError, PlatformResult};
use sx_platform::fake::{
    FakeCursorAndWallpaper, FixtureScreenCapturer, RecordingSoundPlayer, ScriptedWindowInspector,
};
use sx_platform::windows::{WindowInfo, WindowInspector};

/// One ordered log of everything that happens (events, waits, list calls).
pub type Log = Arc<Mutex<Vec<String>>>;

/// Appends to the log.
fn note(log: &Log, text: impl Into<String>) {
    log.lock().unwrap().push(text.into());
}

/// A rectangle in physical pixels.
pub fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect<Physical> {
    Rect::new(x, y, w, h)
}

/// A window of the scripted desktop.
pub fn win(id: &str, title: &str, bounds: Rect<Physical>, process: &str) -> WindowInfo {
    WindowInfo {
        id: id.to_owned(),
        title: title.to_owned(),
        process_name: process.to_owned(),
        bounds,
        is_minimized: false,
        is_maximized: false,
        parent_id: None,
    }
}

/// What makes a capture fail.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Fail {
    /// Works.
    No,
    /// Like macOS without Screen Recording permission.
    Permission,
    /// Any other error.
    Other,
}

/// The fixture screen, recording every request and able to fail on demand.
pub struct SpyCapturer {
    pub inner: FixtureScreenCapturer,
    pub log: Log,
    pub calls: Mutex<Vec<String>>,
    pub fail: Mutex<Fail>,
    pub transparent: AtomicBool,
    pub plain_pixels: Mutex<Option<Vec<CapturedFrame>>>,
    /// How long a display grab takes (F7-02: the overlay must not wait for it).
    pub grab_time: Mutex<std::time::Duration>,
}

impl ScreenCapturer for SpyCapturer {
    fn supports(&self) -> Vec<CaptureSupport> {
        // The transparent capability can be switched off to test the "supported" condition.
        let transparent = self.transparent.load(Ordering::Acquire);
        self.inner
            .supports()
            .into_iter()
            .filter(|c| transparent || !matches!(c, CaptureSupport::TransparentWindow))
            .collect()
    }

    fn capture_displays(
        &self,
        request: &DisplayCaptureRequest,
        cancel: &dyn Cancel,
    ) -> PlatformResult<Vec<CapturedFrame>> {
        note(&self.log, "capture");
        let ids = request
            .display_ids
            .as_ref()
            .map_or_else(|| "all".to_owned(), |i| i.join(","));
        self.calls.lock().unwrap().push(format!(
            "displays:{ids}{}",
            if request.include_cursor { "|cursor" } else { "" }
        ));
        // The grab takes its scripted time, a real wait, as the OS call does
        std::thread::sleep(*self.grab_time.lock().unwrap());
        // The scripted failure decides the result.
        let result = match *self.fail.lock().unwrap() {
            Fail::Permission => Err(PlatformError::Permission("screen recording".into())),
            Fail::Other => Err(PlatformError::Io("boom".into())),
            Fail::No => self.inner.capture_displays(request, cancel),
        };
        // The end of the grab, success or not
        note(&self.log, "grabbed");
        result
    }

    fn capture_window(
        &self,
        request: &WindowCaptureRequest,
        cancel: &dyn Cancel,
    ) -> PlatformResult<CapturedFrame> {
        self.calls
            .lock()
            .unwrap()
            .push(format!("window:{}", request.window_id));
        self.inner.capture_window(request, cancel)
    }
}

/// The scripted window list with an ordered log and a switch that makes every query fail.
pub struct SpyWindows {
    pub inner: ScriptedWindowInspector,
    pub log: Log,
    pub broken: AtomicBool,
    pub broken_list_only: AtomicBool,
}

impl WindowInspector for SpyWindows {
    fn active_window(&self) -> PlatformResult<Option<WindowInfo>> {
        // A platform without window detection fails every query.
        if self.broken.load(Ordering::Acquire) {
            // Report the missing support.
            return Err(PlatformError::Unsupported("window detection"));
        }
        self.inner.active_window()
    }

    fn list_windows(&self, include_children: bool) -> PlatformResult<Vec<WindowInfo>> {
        note(&self.log, "list");
        // The list can fail alone, or together with every other query.
        if self.broken.load(Ordering::Acquire) || self.broken_list_only.load(Ordering::Acquire) {
            // Report the missing support.
            return Err(PlatformError::Unsupported("window detection"));
        }
        self.inner.list_windows(include_children)
    }

    fn is_fullscreen_active(&self) -> PlatformResult<bool> {
        self.inner.is_fullscreen_active()
    }
}

/// The shell: logs, collects messages, hides a main window that can be switched off.
pub struct SpyShell {
    pub log: Log,
    pub messages: Mutex<Vec<Message>>,
    pub own: AtomicBool,
}

impl CaptureShell for SpyShell {
    fn close_toast(&self) {
        note(&self.log, "close-toast");
    }

    fn hide_main_window(&self) -> Option<Restore> {
        note(&self.log, "hide");
        let log = Arc::clone(&self.log);
        Some(Box::new(move || note(&log, "restore")))
    }

    fn show_message(&self, message: Message) {
        self.messages.lock().unwrap().push(message);
    }

    fn is_own_window(&self, _window: &WindowInfo) -> bool {
        self.own.load(Ordering::Acquire)
    }
}

/// The overlay: answers with a scripted selection and records what it was asked.
pub struct ScriptSelector {
    pub selection: Mutex<Option<Selection>>,
    pub live: AtomicBool,
    /// `(allow_annotation, live, mode is rectangle)` per request.
    pub requests: Mutex<Vec<(bool, bool, bool)>>,
    pub prepared: Mutex<u32>,
    pub log: Log,
}

impl RegionSelector for ScriptSelector {
    fn prepare(&self) {
        *self.prepared.lock().unwrap() += 1;
    }

    fn is_live(&self) -> bool {
        self.live.load(Ordering::Acquire)
    }

    fn open(&self, displays: &[OverlaySpec]) {
        // The ids of the windows asked for, in order
        let ids: Vec<&str> = displays.iter().map(|d| d.display_id.as_str()).collect();
        note(&self.log, format!("overlay-open:{}", ids.join(",")));
    }

    fn close(&self) {
        note(&self.log, "overlay-close");
    }

    fn select(&self, request: &SelectRequest<'_>) -> Option<Selection> {
        self.requests.lock().unwrap().push((
            request.allow_annotation,
            request.live,
            matches!(request.mode, sx_feature_capture::SelectMode::Rectangle),
        ));
        self.selection.lock().unwrap().clone()
    }
}

/// Records every wait instead of sleeping.
pub struct SpySettle {
    pub log: Log,
}

impl Settle for SpySettle {
    fn sleep(&self, ms: u64) {
        note(&self.log, format!("sleep:{ms}"));
    }
}

/// Desktop icons the test controls.
pub struct SpyIcons {
    pub visible: AtomicBool,
    pub log: Log,
}

impl DesktopIcons for SpyIcons {
    fn are_visible(&self) -> bool {
        self.visible.load(Ordering::Acquire)
    }

    fn set_visible(&self, visible: bool) {
        self.visible.store(visible, Ordering::Release);
        // The order of the show and hide calls is part of what the tests check.
        note(&self.log, if visible { "icons-shown" } else { "icons-hidden" });
    }
}

/// Window activation the test controls.
pub struct SpyActivator {
    pub foreground: AtomicBool,
    pub activated: Mutex<Vec<String>>,
}

impl WindowActivator for SpyActivator {
    fn activate(&self, window: &WindowInfo) {
        self.activated.lock().unwrap().push(window.id.clone());
    }

    fn is_foreground(&self, _window: &WindowInfo) -> bool {
        self.foreground.load(Ordering::Acquire)
    }
}

/// How a rig is built.
#[derive(Default)]
pub struct Opts {
    /// Desktop icon control with this initial visibility; `None` is an OS without it.
    pub icons: Option<bool>,
    /// Window activation with this foreground answer; `None` captures windows as they are.
    pub activator: Option<bool>,
}

/// A capture flow over the fixture screen and the doubles.
pub struct Rig {
    pub flow: CaptureFlow,
    pub spy: Arc<SpyCapturer>,
    pub windows: Arc<SpyWindows>,
    pub cursor: Arc<FakeCursorAndWallpaper>,
    pub sound: Arc<RecordingSoundPlayer>,
    pub shell: Arc<SpyShell>,
    pub selector: Arc<ScriptSelector>,
    pub icons: Arc<SpyIcons>,
    pub activator: Arc<SpyActivator>,
    pub log: Log,
}

impl Rig {
    /// A rig on the display layout fixture `layout` (`single`, `two-mixed-dpi`, `negative-origin`).
    pub fn new(layout: &str, opts: Opts) -> Self {
        // The fixture screen with every double sharing one ordered log.
        // Then the optional adapters the capture flow gets.
        let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../fixtures/display-layouts")
            .join(layout);
        let log: Log = Log::default();
        let spy = Arc::new(SpyCapturer {
            inner: FixtureScreenCapturer::from_folder(&folder).unwrap(),
            log: Arc::clone(&log),
            calls: Mutex::default(),
            fail: Mutex::new(Fail::No),
            transparent: AtomicBool::new(true),
            plain_pixels: Mutex::default(),
            grab_time: Mutex::default(),
        });
        let windows = Arc::new(SpyWindows {
            inner: ScriptedWindowInspector::new(),
            log: Arc::clone(&log),
            broken: AtomicBool::new(false),
            broken_list_only: AtomicBool::new(false),
        });
        let cursor = Arc::new(FakeCursorAndWallpaper::new());
        let sound = Arc::new(RecordingSoundPlayer::new());
        let shell = Arc::new(SpyShell {
            log: Arc::clone(&log),
            messages: Mutex::default(),
            own: AtomicBool::new(false),
        });
        let selector = Arc::new(ScriptSelector {
            selection: Mutex::new(None),
            live: AtomicBool::new(false),
            requests: Mutex::default(),
            prepared: Mutex::new(0),
            log: Arc::clone(&log),
        });
        let icons = Arc::new(SpyIcons {
            visible: AtomicBool::new(opts.icons.unwrap_or(true)),
            log: Arc::clone(&log),
        });
        let activator = Arc::new(SpyActivator {
            foreground: AtomicBool::new(opts.activator.unwrap_or(true)),
            activated: Mutex::default(),
        });
        let adapters = CaptureAdapters {
            shell: shell.clone(),
            selector: selector.clone(),
            settle: Arc::new(SpySettle {
                log: Arc::clone(&log),
            }),
            icons: opts.icons.map(|_| icons.clone() as Arc<dyn DesktopIcons>),
            activator: opts
                .activator
                .map(|_| activator.clone() as Arc<dyn WindowActivator>),
        };
        let flow = CaptureFlow::with_parts(
            spy.clone(),
            Arc::new(spy.inner.clone()),
            windows.clone(),
            cursor.clone(),
            sound.clone(),
            adapters,
        );
        Self {
            flow,
            spy,
            windows,
            cursor,
            sound,
            shell,
            selector,
            icons,
            activator,
            log,
        }
    }

    /// Makes `list` the desktop (front to back) with `active` in front, and capturable.
    pub fn desktop(&self, list: Vec<WindowInfo>, active: Option<&str>) {
        self.spy.inner.clone().with_windows(list.clone());
        self.windows.inner.set_windows(list, active);
    }

    /// Puts the cursor at `(x, y)`.
    pub fn cursor_at(&self, x: f64, y: f64) {
        self.cursor.set_cursor(Some(CursorSnapshot {
            image: RgbaImage {
                width: 1,
                height: 1,
                data: vec![0u8; 4].into(),
            },
            hotspot: Point::new(0.0, 0.0),
            position: Point::new(x, y),
            scale_factor: 1.0,
        }));
    }

    /// The overlay will pick `rect` (and nothing else).
    pub fn pick(&self, rect: Rect<Physical>) {
        *self.selector.selection.lock().unwrap() = Some(Selection {
            rect,
            window_id: None,
            annotated: None,
        });
    }

    /// Captures `kind` with default options.
    pub fn capture(&self, kind: CaptureKind, s: &CaptureSettings) -> Outcome {
        self.capture_with(kind, s, &CaptureOptions::default())
    }

    /// Captures `kind`.
    pub fn capture_with(&self, kind: CaptureKind, s: &CaptureSettings, o: &CaptureOptions) -> Outcome {
        self.flow.capture(kind, s, o, &CancelToken::default())
    }

    /// The display requests so far (`displays:<ids>[|cursor]`) and window requests (`window:<id>`).
    pub fn calls(&self) -> Vec<String> {
        self.spy.calls.lock().unwrap().clone()
    }

    /// The log without waits and list calls.
    pub fn events(&self) -> Vec<String> {
        self.log
            .lock()
            .unwrap()
            .iter()
            .filter(|e| {
                !e.starts_with("sleep:") && *e != "list" && *e != "grabbed" && !e.starts_with("overlay-")
            })
            .cloned()
            .collect()
    }

    /// The waits in order, in milliseconds.
    pub fn sleeps(&self) -> Vec<u64> {
        self.log
            .lock()
            .unwrap()
            .iter()
            .filter_map(|e| e.strip_prefix("sleep:").and_then(|n| n.parse().ok()))
            .collect()
    }

    /// The full log, waits and list calls included.
    pub fn order(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }

    /// The messages shown to the user.
    pub fn messages(&self) -> Vec<Message> {
        self.shell.messages.lock().unwrap().clone()
    }

    /// How many times the capture sound played.
    pub fn sounds(&self) -> usize {
        self.sound.played().len()
    }

    /// The pixels the fixture gives for display `id`.
    pub fn frame(&self, id: &str) -> CapturedFrame {
        let request = DisplayCaptureRequest {
            display_ids: Some(vec![id.to_owned()]),
            include_cursor: false,
            max_pixels: None,
        };
        self.spy
            .inner
            .capture_displays(&request, &CancelToken::default())
            .unwrap()
            .remove(0)
    }
}

/// Settings from `("Section.Key", value)` pairs over a base that hides the cursor and saves the image
/// (`AfterCaptureJob` is a top-level key).
pub fn cfg(parts: &[(&str, Value)]) -> CaptureSettings {
    let mut root = json!({
        "CaptureSettings": { "ShowCursor": false },
        "AfterCaptureJob": "SaveImageToFile",
    });
    // Each part is a `Section.Key` path or a top-level key.
    for (path, value) in parts {
        // Set the key inside its section, or at the top level.
        match path.split_once('.') {
            Some((section, key)) => root[section][key] = value.clone(),
            None => root[*path] = value.clone(),
        }
    }
    CaptureSettings::from_json(&root)
}

/// Row `row` of an image from column `x` for `n` pixels, as bytes.
pub fn row(image: &RgbaImage, row: usize, x: usize, n: usize) -> Vec<u8> {
    let stride = image.width as usize * 4;
    image.data[row * stride + x * 4..row * stride + (x + n) * 4].to_vec()
}
