//! `WindowInspector` and `WindowController` (architect §7.11).
//!
//! Original: `NativeMethods` window enumeration in `ShareX.HelpersLib`, `WindowInfo`, `SimpleWindowInfo`.
//! Ported from: `$TS packages/core/src/interfaces/capture.ts` (`WindowInspector`, `WindowController`).

use crate::error::{PlatformError, PlatformResult};
use sx_geometry::{Physical, Point, Rect};

/// One top-level window.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowInfo {
    /// Id valid for this run.
    pub id: String,
    /// Title bar text.
    pub title: String,
    /// Owning process name (`%pn`).
    pub process_name: String,
    /// Physical pixels in virtual-screen coordinates.
    pub bounds: Rect<Physical>,
    /// Minimised.
    pub is_minimized: bool,
    /// Maximised.
    pub is_maximized: bool,
    /// Parent window id for child windows.
    pub parent_id: Option<String>,
}

/// One platform-specific row of the inspect window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowDetail {
    /// Row name.
    pub name: String,
    /// Row value.
    pub value: String,
}

/// A control found under a point.
#[derive(Clone, Debug, PartialEq)]
pub struct ControlInfo {
    /// The control as a window.
    pub window: WindowInfo,
    /// Its detail rows.
    pub details: Vec<WindowDetail>,
}

/// Window detection, `%t` / `%pn` tokens and active-window capture.
pub trait WindowInspector: Send + Sync {
    /// The foreground window, if any.
    fn active_window(&self) -> PlatformResult<Option<WindowInfo>>;
    /// Windows in z-order, top first.
    fn list_windows(&self, include_children: bool) -> PlatformResult<Vec<WindowInfo>>;
    /// Extra inspect rows; `Unsupported` where the OS reports nothing more.
    fn describe(&self, _id: &str) -> PlatformResult<Vec<WindowDetail>> {
        Err(PlatformError::Unsupported("window.inspect"))
    }
    /// The control under a physical point; `Unsupported` where controls are part of `list_windows`.
    fn control_at(&self, _point: Point<Physical>) -> PlatformResult<Option<ControlInfo>> {
        Err(PlatformError::Unsupported("window.control-at"))
    }
    /// True while a fullscreen app owns the display.
    fn is_fullscreen_active(&self) -> PlatformResult<bool> {
        Err(PlatformError::Unsupported("fullscreen-detect"))
    }
}

/// Changes other apps' windows and the cursor.
pub trait WindowController: Send + Sync {
    /// Whether `set_top_most` can ever work here; `false` where the OS has no way to change another app's window level.
    fn can_set_top_most(&self) -> bool {
        true
    }
    /// Whether `set_opacity` can ever work here; `false` where the OS has no way to fade another app's window.
    fn can_set_opacity(&self) -> bool {
        false
    }
    /// Keeps the window above others.
    fn set_top_most(&self, id: &str, on: bool) -> PlatformResult<()>;
    /// Removes or restores the window border.
    fn set_borderless(&self, id: &str, on: bool) -> PlatformResult<()>;
    /// Window opacity in percent, 10 to 100; anything else is `Invalid`.
    fn set_opacity(&self, _id: &str, _percent: u8) -> PlatformResult<()> {
        Err(PlatformError::Unsupported("window.opacity"))
    }
    /// Moves the cursor (region overlay arrow keys).
    fn set_cursor_position(&self, point: Point<Physical>) -> PlatformResult<()>;
}
