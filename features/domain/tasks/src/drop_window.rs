//! Where the drag-and-drop upload window sits and how opaque it is (S-SHELL-11).
//!
//! Original: `DragDropUploadWindow` placement. Ported from: `$TS packages/core/src/features/pipeline/drop-window.ts`
//! (`dropWindowBounds`, `dropOpacityOf`) and its reader of the `Drop*` members of the application settings.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A rectangle in UI points.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DropRect {
    /// Left edge.
    pub x: f64,
    /// Top edge.
    pub y: f64,
    /// Width.
    pub width: f64,
    /// Height.
    pub height: f64,
}

/// The five `Drop*` members of the application settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DropWindowSettings {
    /// `DropSize`: the side of the square window.
    pub size: f64,
    /// `DropOffset`: the gap to the edges the alignment names.
    pub offset: f64,
    /// `DropAlignment`: one of the nine `ImageContentAlignment` names.
    pub alignment: String,
    /// `DropOpacity`: 0-255 while idle.
    pub opacity: f64,
    /// `DropHoverOpacity`: 0-255 while something is dragged over the window.
    pub hover_opacity: f64,
}

impl Default for DropWindowSettings {
    /// The schema defaults of `ApplicationConfig`.
    fn default() -> Self {
        Self {
            size: 150.0,
            offset: 5.0,
            alignment: "BottomRight".into(),
            opacity: 100.0,
            hover_opacity: 255.0,
        }
    }
}

/// `Math.round` of JavaScript: halves go up, so centring matches the original numbers.
fn js_round(value: f64) -> f64 {
    (value + 0.5).floor()
}

/// The window rectangle for `size`, `offset` and `alignment` inside `area` (the work area, so the dock stays free).
pub fn drop_window_bounds(area: DropRect, size: f64, offset: f64, alignment: &str) -> DropRect {
    // The window is at least one point wide
    let size = js_round(size).max(1.0);
    // Horizontal placement: the Left / Center / Right column of the alignment name
    let left = area.x + offset;
    let right = area.x + area.width - size - offset;
    let centre_x = area.x + js_round((area.width - size) / 2.0);
    // The name ends with the column
    let x = if alignment.ends_with("Left") {
        left
    } else if alignment.ends_with("Right") {
        right
    } else {
        centre_x
    };
    // Vertical placement: the Top / Middle / Bottom row of the alignment name
    let top = area.y + offset;
    let bottom = area.y + area.height - size - offset;
    let centre_y = area.y + js_round((area.height - size) / 2.0);
    // The name starts with the row
    let y = if alignment.starts_with("Top") {
        top
    } else if alignment.starts_with("Bottom") {
        bottom
    } else {
        centre_y
    };
    DropRect {
        x,
        y,
        width: size,
        height: size,
    }
}

/// `DropOpacity` / `DropHoverOpacity` are 0-255 in the settings; a window takes 0-1.
pub fn drop_opacity_of(value: f64) -> f64 {
    (value / 255.0).clamp(0.0, 1.0)
}

/// The idle and the hover opacity as the bytes the drop window draws with (0-255, values beyond the ends clamped).
pub fn drop_opacity_bytes(settings: &DropWindowSettings) -> (u8, u8) {
    // `drop_opacity_of` clamps to 0-1, so the product is a byte
    let byte = |value: f64| (drop_opacity_of(value) * 255.0).round() as u8;
    (byte(settings.opacity), byte(settings.hover_opacity))
}

/// The five members of `config` (the application document); a member that is missing or of another type keeps its default.
pub fn drop_window_settings_of(config: &Value) -> DropWindowSettings {
    let d = DropWindowSettings::default();
    DropWindowSettings {
        size: config["DropSize"].as_f64().unwrap_or(d.size),
        offset: config["DropOffset"].as_f64().unwrap_or(d.offset),
        alignment: config["DropAlignment"]
            .as_str()
            .map_or(d.alignment, str::to_owned),
        opacity: config["DropOpacity"].as_f64().unwrap_or(d.opacity),
        hover_opacity: config["DropHoverOpacity"].as_f64().unwrap_or(d.hover_opacity),
    }
}
