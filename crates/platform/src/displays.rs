//! `Displays`: the monitors and their layout in the virtual screen (architect §7.11).
//!
//! Original: `Screen.AllScreens` / `CaptureHelpers.GetScreenBounds`. Ported from: `$TS packages/core/src/interfaces/capture.ts`
//! (`DisplayInfo`).

use crate::error::PlatformResult;
use sx_geometry::{Dip, Physical, Rect};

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

impl DisplayInfo {
    /// The work area in UI points: the physical pixels over this display's scale (a scale that is not positive counts as 1).
    pub fn work_area_points(&self) -> Rect<Dip> {
        // A broken scale must not divide by zero
        let scale = if self.scale_factor > 0.0 {
            self.scale_factor
        } else {
            1.0
        };
        let w = &self.work_area;
        Rect::new(w.x / scale, w.y / scale, w.width / scale, w.height / scale)
    }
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
