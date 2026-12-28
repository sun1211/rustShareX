//! The desktop side of capture: the shell adapter, the pipeline settings and the warm-up host (plan B-11, card R5-10).
//!
//! Original: `CaptureBase` hiding the main form and `TaskHelpers`' folder rules. Ported from: `$TS`
//! `apps/desktop/src/main/{capture-shell,capture-warmup}.ts`. The capture runs on job threads, so the window changes
//! and the messages it asks for are queued here and applied by the UI thread on the next frame.

use egui::{Context, ViewportCommand};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use sx_contracts::flags::AfterCaptureTasks;
use sx_contracts::message::Message as UiMessage;
use sx_feature_capture::ports::{CaptureShell, Message, Restore};
use sx_feature_capture::targets_cache::{Now, Read, TargetsCache};
use sx_feature_capture::warmup::WarmupHost;
use sx_feature_tasks::pipeline::{PipelineHooks, PipelineSettings};
use sx_menu_model::{CaptureWindow, Monitor};
use sx_platform::capture::{DisplayCaptureRequest, ScreenCapturer};
use sx_platform::displays::Displays;
use sx_platform::permissions::{PermissionInspector, PermissionKind, PermissionStatus};
use sx_platform::windows::WindowInspector;
use sx_ui_kit::waker::UiWaker;

/// Pipeline hooks for the features that own no screen yet: every optional step reports itself unavailable.
pub struct NoHooks;

impl PipelineHooks for NoHooks {}

/// What the capture asked of the window since the last frame.
#[derive(Default)]
struct Requests {
    hide: AtomicBool,
    show: AtomicBool,
    visible: AtomicBool,
    close_toast: AtomicBool,
    /// The window state an auto-capture run asked for: `MINIMIZE_NONE`, `MINIMIZE_HIDE` or `MINIMIZE_SHOW`.
    minimize: AtomicU8,
    messages: Mutex<Vec<Message>>,
    /// How a capture thread wakes the UI (the context itself is not kept).
    waker: Mutex<Option<UiWaker>>,
}

/// No window change is waiting.
const MINIMIZE_NONE: u8 = 0;
/// An auto-capture run hides the window while it goes.
const MINIMIZE_HIDE: u8 = 1;
/// The run is over: the window comes back (without taking the focus).
const MINIMIZE_SHOW: u8 = 2;

/// The shared queue between the capture threads and the UI thread.
#[derive(Clone)]
pub struct CaptureBridge(Arc<Requests>);

impl CaptureBridge {
    /// A bridge whose window starts visible or hidden (`-silent`).
    pub fn new(visible: bool) -> Self {
        let requests = Requests::default();
        requests.visible.store(visible, Ordering::SeqCst);
        Self(Arc::new(requests))
    }

    /// Remembers the waker so a capture thread can wake the UI.
    pub fn attach(&self, waker: UiWaker) {
        *self.0.waker.lock().unwrap_or_else(PoisonError::into_inner) = Some(waker);
    }

    /// An auto-capture run hides the window (`minimized`) or gives it back; the next frame applies it.
    pub fn set_minimized(&self, minimized: bool) {
        // A run that hides the window asks for a hide; the end of the run asks for the window back
        let request = if minimized { MINIMIZE_HIDE } else { MINIMIZE_SHOW };
        self.0.minimize.store(request, Ordering::SeqCst);
        self.wake();
    }

    /// Records that the user showed or hid the window by hand.
    pub fn set_visible(&self, visible: bool) {
        self.0.visible.store(visible, Ordering::SeqCst);
    }

    /// Wakes the UI so it applies what was queued.
    fn wake(&self) {
        // Without a waker (tests, headless) there is no frame to wake
        if let Some(waker) = self
            .0
            .waker
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
        {
            waker.wake();
        }
    }

    /// UI thread: true once after a capture asked to close the toast still on screen (`ToastWindowAutoHide`).
    pub fn take_close_toast(&self) -> bool {
        self.0.close_toast.swap(false, Ordering::SeqCst)
    }

    /// UI thread: applies the queued hide and show, and returns the messages to show.
    pub fn apply(&self, ctx: &Context) -> (Vec<Message>, bool) {
        // The window change of an auto-capture run: a plain show or hide, no focus change
        match self.0.minimize.swap(MINIMIZE_NONE, Ordering::SeqCst) {
            MINIMIZE_HIDE => ctx.send_viewport_cmd(ViewportCommand::Visible(false)),
            MINIMIZE_SHOW => ctx.send_viewport_cmd(ViewportCommand::Visible(true)),
            // Nothing waits
            _ => {}
        }
        // A hide asked for and not yet applied
        if self.0.hide.swap(false, Ordering::SeqCst) {
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        }
        // A restore asked for after the capture
        let restored = self.0.show.swap(false, Ordering::SeqCst);
        // Show and focus the window again when a capture asked for it
        if restored {
            ctx.send_viewport_cmd(ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        }
        let messages = std::mem::take(&mut *self.0.messages.lock().unwrap_or_else(PoisonError::into_inner));
        (messages, restored)
    }
}

impl CaptureShell for CaptureBridge {
    fn close_toast(&self) {
        // The toast belongs to the UI thread: the request is queued and the next frame closes it
        self.0.close_toast.store(true, Ordering::SeqCst);
        self.wake();
    }

    fn hide_main_window(&self) -> Option<Restore> {
        // A window that is not visible is not hidden again, so it is not shown afterwards either
        if !self.0.visible.swap(false, Ordering::SeqCst) {
            return None;
        }
        self.0.hide.store(true, Ordering::SeqCst);
        self.wake();
        let bridge = self.clone();
        // The restore shows it again once the capture is done
        Some(Box::new(move || {
            bridge.0.visible.store(true, Ordering::SeqCst);
            bridge.0.show.store(true, Ordering::SeqCst);
            bridge.wake();
        }))
    }

    fn show_message(&self, message: Message) {
        self.0
            .messages
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(message);
        self.wake();
    }
}

/// The toast text key of a capture message (the catalog is `crates/kernel/i18n/en.ftl`).
pub fn toast_message(message: &Message) -> UiMessage {
    // One catalog message per message kind
    match message {
        Message::WindowNotFound => sx_kernel::error::capture_window_message(),
        Message::PermissionNeeded(_) => sx_kernel::error::capture_permission_message(),
        Message::CaptureFailed => sx_kernel::error::capture_failed_message(),
        Message::RegionNotSet => sx_kernel::error::capture_region_message(),
        Message::TargetGone => sx_kernel::error::capture_target_message(),
    }
}

/// The pipeline settings of a fresh install: screenshots under the personal folder, Copy and Save after capture.
pub fn pipeline_settings(personal: &Path) -> PipelineSettings {
    PipelineSettings {
        after_capture: (AfterCaptureTasks::COPY_IMAGE_TO_CLIPBOARD | AfterCaptureTasks::SAVE_IMAGE_TO_FILE)
            .bits(),
        save_dir: personal.join("Screenshots").to_string_lossy().into_owned(),
        recovery_dir: personal.join("Recovery").to_string_lossy().into_owned(),
        ..PipelineSettings::default()
    }
}

/// The windows and monitors the Capture submenus list, read through the shared cache.
pub struct MenuTargets {
    cache: TargetsCache<(Vec<CaptureWindow>, Vec<Monitor>)>,
    /// The monitors, also read for the primary display's work area.
    displays: Arc<dyn Displays>,
}

impl MenuTargets {
    /// Targets read from the platform's window and display lists.
    pub fn new(windows: Arc<dyn WindowInspector>, displays: Arc<dyn Displays>) -> Self {
        let started = std::time::Instant::now();
        let listed = Arc::clone(&displays);
        let read: Read<(Vec<CaptureWindow>, Vec<Monitor>)> = Box::new(move || {
            // A window list the OS refuses (no permission) is an empty submenu, not an error
            let windows = windows.list_windows(false).unwrap_or_default();
            let monitors = listed.list().map_err(|e| e.to_string())?;
            Ok((
                windows
                    .into_iter()
                    // Untitled and minimised windows are not offered
                    .filter(|w| !w.title.is_empty() && !w.is_minimized)
                    .map(|w| CaptureWindow {
                        id: w.id,
                        title: w.title,
                    })
                    .collect(),
                monitors
                    .into_iter()
                    .map(|d| Monitor {
                        width: d.bounds.width.max(0.0) as u32,
                        height: d.bounds.height.max(0.0) as u32,
                    })
                    .collect(),
            ))
        });
        let now: Now = Box::new(move || started.elapsed().as_millis() as u64);
        Self {
            cache: TargetsCache::new(read, now),
            displays,
        }
    }

    /// Says whether a point (in UI points) is on one of the monitors; a window remembered at a place that is not is opened where
    /// the system puts it. Read each time, so a monitor that was unplugged since is noticed.
    pub fn display_check(&self) -> Arc<dyn Fn(f64, f64) -> bool + Send + Sync> {
        let displays = Arc::clone(&self.displays);
        Arc::new(move |x, y| {
            // Monitors the OS will not list hold no point
            let listed = displays.list().unwrap_or_default();
            crate::main_bounds::point_on_display(&listed, x, y)
        })
    }

    /// Where the drag-and-drop upload window is placed: the work area of the primary display in UI points, read each
    /// time (`$TS` `openDropWindow`); `None` when the monitors cannot be listed.
    pub fn work_area_source(&self) -> sx_feature_tasks::ui::upload_shell::WorkAreaSource {
        let displays = Arc::clone(&self.displays);
        Arc::new(move || {
            // A refusal from the OS (unsupported, no permission) leaves the window where the shell opened it
            let list = displays.list().ok()?;
            // The primary display, else the first one listed
            let chosen = list.iter().find(|d| d.is_primary).or_else(|| list.first())?;
            let w = chosen.work_area_points();
            Some(sx_feature_tasks::drop_window::DropRect {
                x: w.x,
                y: w.y,
                width: w.width,
                height: w.height,
            })
        })
    }

    /// The lists, fresh when the menu is about to show; empty lists when the read failed.
    pub fn get(&self, fresh: bool) -> (Vec<CaptureWindow>, Vec<Monitor>) {
        self.cache.get(fresh).unwrap_or_default()
    }
}

/// The side of the corner a warm-up grabs from each display, in pixels.
const WARM_UP_PIXELS: u32 = 64;

/// The warm-up host: permission decides whether warming is allowed, a tiny grab is the warm call.
pub struct DesktopWarmHost {
    /// Reads the Screen Recording status without prompting.
    pub permissions: Arc<dyn PermissionInspector>,
    /// The grab a warm-up makes.
    pub capturer: Arc<dyn ScreenCapturer>,
    /// The clock in milliseconds.
    pub clock: Arc<dyn Fn() -> u64 + Send + Sync>,
}

impl WarmupHost for DesktopWarmHost {
    fn enabled(&self) -> bool {
        // Never warm (and so never prompt) unless the permission is already granted
        matches!(
            self.permissions.status(PermissionKind::ScreenRecording),
            Ok(PermissionStatus::Granted | PermissionStatus::NotApplicable)
        )
    }

    fn grabbing(&self) -> bool {
        false
    }

    fn call(&self, _command: &str) -> Result<(), String> {
        // A tiny corner of each display: the OS-side set-up of a grab is what the warm-up buys, never a whole display
        let request = DisplayCaptureRequest {
            display_ids: None,
            include_cursor: false,
            max_pixels: Some(WARM_UP_PIXELS),
        };
        // The pictures are dropped: only the OS-side set-up matters
        self.capturer
            .capture_displays(&request, &sx_contracts::cancel::CancelToken::default())
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    fn no_throttle(&self, _pids: &[u32]) {}

    fn now(&self) -> u64 {
        (self.clock)()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn a_hidden_window_is_not_hidden_or_restored_again() {
        let bridge = CaptureBridge::new(false);
        // Nothing to hide, so nothing to restore
        assert!(bridge.hide_main_window().is_none());
    }

    #[test]
    fn a_visible_window_is_hidden_once_and_restored_by_the_handle() {
        let bridge = CaptureBridge::new(true);
        let restore = bridge.hide_main_window().expect("hidden");
        // A second capture during the first finds it already hidden
        assert!(bridge.hide_main_window().is_none());
        restore();
        assert!(bridge.0.show.load(Ordering::SeqCst));
        assert!(bridge.0.visible.load(Ordering::SeqCst));
    }

    #[test]
    fn messages_wait_for_the_ui_thread() {
        let bridge = CaptureBridge::new(true);
        // A message from a capture thread waits in the queue
        bridge.show_message(Message::WindowNotFound);
        let taken = std::mem::take(&mut *bridge.0.messages.lock().unwrap());
        assert_eq!(taken, vec![Message::WindowNotFound]);
        // It becomes the catalog text of its kind
        assert_eq!(
            toast_message(&Message::WindowNotFound).key,
            "error.capture.window"
        );
    }

    #[test]
    fn the_screenshots_go_under_the_personal_folder() {
        let settings = pipeline_settings(Path::new("/p"));
        // Compared as paths: Windows joins with a backslash
        assert_eq!(Path::new(&settings.save_dir), Path::new("/p/Screenshots"));
        assert_eq!(Path::new(&settings.recovery_dir), Path::new("/p/Recovery"));
    }
}
