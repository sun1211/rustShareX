//! The pieces of a capture that belong to the app shell, not to the OS: the main window, the region overlay, the
//! settle waits, the desktop icons and window activation.
//!
//! Original: `CaptureBase` calling `Form.Hide`, `RegionCaptureForm`, `Thread.Sleep`, `DesktopIconManager` and
//! `NativeMethods.ActivateWindow`. Ported from: `$TS` `CaptureShell`, `RegionSelector`, `DesktopIcons` and the
//! `sleep`/`activateWindow`/`isForeground` deps of `capture-service.ts`. The desktop app implements them (the overlay
//! is card R5-11); [`CaptureAdapters::headless`] is the no-UI default.

use crate::overlay::layout::OverlaySpec;
use crate::overlay::options::RegionCaptureOptions;
use std::sync::Arc;
use std::time::Duration;
use sx_contracts::image::RgbaImage;
use sx_geometry::{Physical, Rect};
use sx_platform::capture::CapturedFrame;
use sx_platform::windows::WindowInfo;

/// A message for the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    /// `CustomWindow` found no window with the configured title ("Unable to find a window with specified window title").
    WindowNotFound,
    /// A missing permission; a click opens the Checklist, where it is granted.
    PermissionNeeded(String),
    /// The screen could not be captured for another reason.
    CaptureFailed,
    /// `CustomRegion` has no region set, or one outside the screen.
    RegionNotSet,
    /// The window or monitor to capture is not there any more.
    TargetGone,
}

/// Brings the main window back after a capture.
pub type Restore = Box<dyn FnOnce() + Send>;

/// The app shell the capture talks to.
pub trait CaptureShell: Send + Sync {
    /// Closes the current toast so it is not captured (`ToastWindowAutoHide`).
    fn close_toast(&self);
    /// Hides the main window; returns what brings it back, or `None` when nothing was hidden.
    fn hide_main_window(&self) -> Option<Restore>;
    /// Shows `message` to the user.
    fn show_message(&self, message: Message);
    /// True when `window` is the main window itself (it is then not hidden for its own capture).
    fn is_own_window(&self, _window: &WindowInfo) -> bool {
        false
    }
}

/// What the overlay is asked for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SelectMode {
    /// A rectangle (the only mode the capture asks for).
    #[default]
    Rectangle,
    /// What the Studio records: a window or a display with one click, or an area that is adjusted and then confirmed (X19).
    StudioSource,
}

/// The request of one region pick.
#[derive(Debug)]
pub struct SelectRequest<'a> {
    /// The frozen displays the overlay draws on.
    pub frames: &'a [CapturedFrame],
    /// What to pick.
    pub mode: SelectMode,
    /// The annotation tools are offered (`!RegionCaptureDisableAnnotation` and not live).
    pub allow_annotation: bool,
    /// The overlay is drawn over the real screen (no frozen picture, so no annotation).
    pub live: bool,
    /// What the overlay obeys (`CaptureSettings.RegionCaptureOptions`).
    pub options: &'a RegionCaptureOptions,
    /// The rectangle of the last region capture, for the last-region action.
    pub last_region: Option<Rect<Physical>>,
}

/// What the user picked.
#[derive(Clone, Debug, PartialEq)]
pub struct Selection {
    /// The rectangle in physical virtual-screen pixels.
    pub rect: Rect<Physical>,
    /// The window the user clicked, when the pick snapped to one.
    pub window_id: Option<String>,
    /// The annotated picture, when the overlay produced one (it is then used as is).
    pub annotated: Option<RgbaImage>,
}

/// The region overlay.
pub trait RegionSelector: Send + Sync {
    /// Called just before the screen is grabbed (the overlay fetches its window rectangles meanwhile).
    fn prepare(&self) {}
    /// The grab of `displays` is starting: the overlay may create its windows now, empty and hidden, so they exist when the
    /// pixels arrive (`select`). The ids are the ones `select` gives the windows of the same frames.
    fn open(&self, _displays: &[OverlaySpec]) {}
    /// The grab failed: the windows asked for with `open` are not needed (`select` was never called).
    fn close(&self) {}
    /// True when the overlay is drawn over the real screen (Windows live selection).
    fn is_live(&self) -> bool {
        false
    }
    /// Asks the user; `None` is a cancel.
    fn select(&self, request: &SelectRequest<'_>) -> Option<Selection>;
}

/// Waits for the screen to redraw.
pub trait Settle: Send + Sync {
    /// Waits `ms` milliseconds (a recording double in tests).
    fn sleep(&self, ms: u64);
}

/// Shows and hides the desktop icons (`DesktopIconManager`; Windows only).
pub trait DesktopIcons: Send + Sync {
    /// True while the icons are shown.
    fn are_visible(&self) -> bool;
    /// Shows or hides the icons.
    fn set_visible(&self, visible: bool);
}

/// Restores a minimised window and brings a background one to the front before a window capture.
pub trait WindowActivator: Send + Sync {
    /// Activates `window`.
    fn activate(&self, window: &WindowInfo);
    /// True when `window` is the foreground window.
    fn is_foreground(&self, window: &WindowInfo) -> bool;
}

/// A selector that always cancels: the overlay is not built yet (R5-11) or there is no screen.
pub struct CancelSelector;

impl RegionSelector for CancelSelector {
    fn select(&self, _request: &SelectRequest<'_>) -> Option<Selection> {
        None
    }
}

/// A shell without windows: nothing to close or hide, messages are dropped.
pub struct NoShell;

impl CaptureShell for NoShell {
    fn close_toast(&self) {}

    fn hide_main_window(&self) -> Option<Restore> {
        None
    }

    fn show_message(&self, _message: Message) {}
}

/// Really waits.
pub struct ThreadSettle;

impl Settle for ThreadSettle {
    fn sleep(&self, ms: u64) {
        std::thread::sleep(Duration::from_millis(ms));
    }
}

/// Every shell piece the capture needs.
#[derive(Clone)]
pub struct CaptureAdapters {
    /// The main window and messages.
    pub shell: Arc<dyn CaptureShell>,
    /// The region overlay.
    pub selector: Arc<dyn RegionSelector>,
    /// The settle waits.
    pub settle: Arc<dyn Settle>,
    /// Desktop icon control; `None` on an OS without it (`CaptureAutoHideDesktopIcons` is then inert).
    pub icons: Option<Arc<dyn DesktopIcons>>,
    /// Window activation; `None` captures windows as they are.
    pub activator: Option<Arc<dyn WindowActivator>>,
}

impl CaptureAdapters {
    /// No shell windows, an overlay that cancels, real waits, no icon control or activation.
    pub fn headless() -> Self {
        Self {
            shell: Arc::new(NoShell),
            selector: Arc::new(CancelSelector),
            settle: Arc::new(ThreadSettle),
            icons: None,
            activator: None,
        }
    }
}
