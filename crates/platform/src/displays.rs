//! `Displays`: the monitors and their layout in the virtual screen (architect §7.11).
//!
//! Original: `Screen.AllScreens` / `CaptureHelpers.GetScreenBounds`. Ported from: `$TS packages/core/src/interfaces/capture.ts`
//! (`DisplayInfo`).

use crate::error::PlatformResult;
use sx_geometry::{Physical, Rect};

/// One monitor.
#[derive(Clone, Debug, PartialEq)]
pub struct DisplayInfo {
    /// Stable id within one run.
    pub id: String,
    /// Name shown to the user.
    pub name: String,
    /// Physical pixels in virtual-screen coordinates (the origin may be negative).
    pub bounds: Rect<Physical>,
    /// The part not covered by taskbars and docks.
    pub work_area: Rect<Physical>,
    /// Device pixels per UI point (1.0, 1.5, 2.0, …).
    pub scale_factor: f64,
    /// True for the primary monitor.
    pub is_primary: bool,
}

/// Receives a notification after the layout changed; it must only post to the inbox.
pub type DisplaysSink = Box<dyn Fn() + Send + Sync>;

/// Lists monitors.
pub trait Displays: Send + Sync {
    /// The monitors now; the primary one is not necessarily first.
    fn list(&self) -> PlatformResult<Vec<DisplayInfo>>;
    /// Sets where layout-change notifications go.
    fn set_change_sink(&self, sink: DisplaysSink) -> PlatformResult<()>;
}
