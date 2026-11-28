//! The canvas's pure rules: click counting, long press and the view shortcuts.
//!
//! Ported from `$TS packages/ui-dom/src/editor/canvas/{editor-canvas.tsx,use-editor-core.ts}`.

use crate::viewport::{Pt, Size, Viewport, actual_size, fit_viewport, zoom_at};

/// How long a finger must rest to open the context menu.
pub const LONG_PRESS_MS: f64 = 500.0;
/// Two presses this close in time (ms) are a double click (the usual system default).
pub const DOUBLE_CLICK_MS: f64 = 500.0;
/// ... and this close in place (screen px).
const DOUBLE_CLICK_SLOP: f64 = 4.0;
/// The side panels follow a drag at most this often (ms); the canvas itself redraws on every move.
pub const LIVE_PANEL_DELAY_MS: f64 = 100.0;

/// The previous press of a click series.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LastPress {
    /// When (ms).
    pub time: f64,
    /// Screen x.
    pub x: f64,
    /// Screen y.
    pub y: f64,
    /// Its click count.
    pub count: u32,
}

/// A button press.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClickPress {
    /// When (ms).
    pub time: f64,
    /// Screen x.
    pub x: f64,
    /// Screen y.
    pub y: f64,
    /// The count the system reported (0 when it does not count).
    pub detail: u32,
}

/// The click count of a press: the system's when it counts, else one more than the previous press when it was soon and close.
#[must_use]
pub fn next_click_count(previous: Option<LastPress>, press: ClickPress) -> u32 {
    // The system counted the clicks itself
    if press.detail > 0 {
        return press.detail;
    }
    // A press soon after the last one, at about the same place, continues the series; anything else starts a new one
    match previous {
        Some(last)
            if press.time - last.time <= DOUBLE_CLICK_MS
                && (press.x - last.x).abs() <= DOUBLE_CLICK_SLOP
                && (press.y - last.y).abs() <= DOUBLE_CLICK_SLOP =>
        {
            last.count + 1
        }
        _ => 1,
    }
}

/// Ctrl+0 reset zoom (100%), Ctrl+Alt+0 fit, Ctrl+1 100%, Ctrl+Plus/Minus zoom around the center; `None` for any other key.
#[must_use]
pub fn view_shortcut(
    code: &str,
    alt: bool,
    viewport: Viewport,
    view: Size,
    image: Size,
    center: Pt,
    pixel_ratio: f64,
) -> Option<Viewport> {
    // One view command per key
    match code {
        // Ctrl+Alt+0 zooms to fit; plain Ctrl+0 resets to 100%
        "Digit0" if alt => Some(fit_viewport(view, image, 16.0, false, pixel_ratio)),
        "Digit0" | "Digit1" => Some(actual_size(view, image, pixel_ratio)),
        "Equal" | "NumpadAdd" => Some(zoom_at(viewport, center, 1.1)),
        "Minus" | "NumpadSubtract" => Some(zoom_at(viewport, center, 1.0 / 1.1)),
        _ => None,
    }
}

/// Decides when the side panels follow a drag: the canvas redraws on every move, the panels at most once per
/// [`LIVE_PANEL_DELAY_MS`], and at once on release.
#[derive(Clone, Copy, Debug, Default)]
pub struct PanelThrottle {
    last: Option<f64>,
}

impl PanelThrottle {
    /// Whether the panels update now (`now` in ms); a release always does.
    pub fn should_update(&mut self, now: f64, released: bool) -> bool {
        // Within the delay of the last update (and not a release): wait for the trailing update
        let waiting = self.last.is_some_and(|last| now - last < LIVE_PANEL_DELAY_MS);
        // Within the delay of the last update a drag waits for the trailing one
        if waiting && !released {
            return false;
        }
        self.last = Some(now);
        true
    }
}
