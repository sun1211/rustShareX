//! The inspect tool's window pick over the capture overlay (R9-06): the user clicks a window on the frozen screen and
//! the overlay's window snapping names it.
//!
//! Original: `InspectWindowForm` (`SelectWindow` / `SelectControl` through `RegionCaptureForm`'s window rectangles).
//! Ported from `$TS` `InspectPicker` (S-TOOL-23a), replaced here by the shared region overlay.

use std::sync::Arc;
use sx_contracts::cancel::CancelToken;
use sx_feature_capture::overlay::hub::OverlayHub;
use sx_feature_capture::overlay::options::RegionCaptureOptions;
use sx_feature_capture::ports::{RegionSelector, SelectMode, SelectRequest};
use sx_feature_tools_screen::system::WindowPicker;
use sx_platform::bundle::Platform;
use sx_platform::capture::{DisplayCaptureRequest, ScreenCapturer};
use sx_platform::windows::{WindowInfo, WindowInspector};

/// The pick over the platform capture, the window list and the shared region overlay.
pub struct OverlayWindowPicker {
    capturer: Arc<dyn ScreenCapturer>,
    windows: Arc<dyn WindowInspector>,
    overlay: Arc<OverlayHub>,
}

impl OverlayWindowPicker {
    /// A pick over the platform and the shared overlay.
    pub fn new(platform: &Platform, overlay: Arc<OverlayHub>) -> Self {
        Self {
            capturer: Arc::clone(&platform.capturer),
            windows: Arc::clone(&platform.windows),
            overlay,
        }
    }
}

/// The id of the smallest window of `list` that holds the point.
pub fn window_at(list: &[WindowInfo], x: f64, y: f64) -> Option<String> {
    list.iter()
        .filter(|w| !w.is_minimized)
        .filter(|w| x >= w.bounds.x && x < w.bounds.right() && y >= w.bounds.y && y < w.bounds.bottom())
        // The innermost window is the smallest one under the point
        .min_by(|a, b| (a.bounds.width * a.bounds.height).total_cmp(&(b.bounds.width * b.bounds.height)))
        .map(|w| w.id.clone())
}

impl WindowPicker for OverlayWindowPicker {
    fn pick(&self, controls: bool) -> Option<String> {
        let request = DisplayCaptureRequest {
            display_ids: None,
            include_cursor: false,
            max_pixels: None,
        };
        // No permission or a failed grab leaves nothing to pick on
        let frames = self
            .capturer
            .capture_displays(&request, &CancelToken::default())
            .ok()?;
        let options = RegionCaptureOptions::default();
        let selection = self.overlay.select(&SelectRequest {
            frames: &frames,
            mode: SelectMode::Rectangle,
            allow_annotation: false,
            live: false,
            options: &options,
            last_region: None,
        })?;
        // A window the overlay snapped to answers directly
        if let (false, Some(id)) = (controls, selection.window_id.clone()) {
            return Some(id);
        }
        // A control (or a free rectangle) is the innermost window under the rectangle's centre
        let list = self.windows.list_windows(controls).ok()?;
        window_at(
            &list,
            selection.rect.x + selection.rect.width / 2.0,
            selection.rect.y + selection.rect.height / 2.0,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sx_geometry::Rect;

    fn win(id: &str, bounds: Rect<sx_geometry::Physical>, minimized: bool) -> WindowInfo {
        WindowInfo {
            id: id.to_owned(),
            title: id.to_owned(),
            process_name: "p".to_owned(),
            bounds,
            is_minimized: minimized,
            is_maximized: false,
            parent_id: None,
        }
    }

    /// Covers: [F-T-25][FS-15-11] the innermost visible window under a point is the answer
    #[test]
    fn the_smallest_visible_window_under_the_point_wins() {
        // Scenario: a big window, a small one inside it, a minimised one on top of both
        let list = [
            win("big", Rect::new(0.0, 0.0, 800.0, 600.0), false),
            win("small", Rect::new(100.0, 100.0, 200.0, 100.0), false),
            win("hidden", Rect::new(100.0, 100.0, 10.0, 10.0), true),
        ];
        assert_eq!(window_at(&list, 150.0, 150.0).as_deref(), Some("small"));
        assert_eq!(window_at(&list, 500.0, 500.0).as_deref(), Some("big"));
        assert_eq!(window_at(&list, 900.0, 900.0), None);
    }
}
