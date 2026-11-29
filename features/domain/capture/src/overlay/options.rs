//! The region overlay's options, read tolerantly from `CaptureSettings.RegionCaptureOptions`.
//!
//! Original: `RegionCaptureOptions`. Ported from: `$TS` `createRegionCaptureOptions` (generated settings model). The JSON
//! keeps the original's PascalCase names; a missing or mistyped value takes the original default (convention §10).

use serde_json::Value;
use sx_capture_math::region_actions::RegionActionOptions;

/// The options one overlay run obeys.
#[derive(Clone, Debug, PartialEq)]
pub struct RegionCaptureOptions {
    /// `QuickCapture`: releasing the mouse completes the capture.
    pub quick_capture: bool,
    /// `DetectWindows`: a hovered window becomes the selection.
    pub detect_windows: bool,
    /// `DetectControls`: child controls are detected as well.
    pub detect_controls: bool,
    /// `ActiveMonitorMode`: only the display under the cursor shows the overlay.
    pub active_monitor_mode: bool,
    /// `BackgroundDimStrength`: percent of black over the frozen screen.
    pub background_dim_strength: f64,
    /// `RegionCaptureActionRightClick`.
    pub right_click: String,
    /// `RegionCaptureActionMiddleClick`.
    pub middle_click: String,
    /// `RegionCaptureActionX1Click`.
    pub x1_click: String,
    /// `RegionCaptureActionX2Click`.
    pub x2_click: String,
    /// `ShowInfo`: the text beside the pointer.
    pub show_info: bool,
    /// `UseCustomInfoText`.
    pub use_custom_info_text: bool,
    /// `CustomInfoText`.
    pub custom_info_text: String,
    /// `ShowMagnifier`.
    pub show_magnifier: bool,
    /// `UseSquareMagnifier`.
    pub use_square_magnifier: bool,
    /// `MagnifierSize`: the box in DIP.
    pub magnifier_size: f64,
    /// `MagnifierPixelCount`: source pixels per side.
    pub magnifier_pixel_count: i64,
    /// `ShowCenterCrosshair`.
    pub show_center_crosshair: bool,
    /// `ShowScreenCrosshair`.
    pub show_screen_crosshair: bool,
}

impl Default for RegionCaptureOptions {
    fn default() -> Self {
        Self {
            quick_capture: true,
            detect_windows: true,
            detect_controls: true,
            active_monitor_mode: false,
            background_dim_strength: 20.0,
            right_click: "RemoveShapeCancelCapture".to_owned(),
            middle_click: "SwapToolType".to_owned(),
            x1_click: "CaptureFullscreen".to_owned(),
            x2_click: "CaptureActiveMonitor".to_owned(),
            show_info: true,
            use_custom_info_text: false,
            custom_info_text: sx_capture_math::info_text::DEFAULT_CUSTOM_INFO_TEXT.to_owned(),
            show_magnifier: true,
            use_square_magnifier: false,
            magnifier_size: 150.0,
            magnifier_pixel_count: 15,
            show_center_crosshair: true,
            show_screen_crosshair: false,
        }
    }
}

impl RegionCaptureOptions {
    /// Reads the options from the `RegionCaptureOptions` object of the capture settings; junk takes the defaults.
    pub fn from_json(object: &Value) -> Self {
        let d = Self::default();
        // One value by its original key, with the default when absent or of another type
        let flag = |key: &str, default: bool| object.get(key).and_then(Value::as_bool).unwrap_or(default);
        let number = |key: &str, default: f64| {
            object
                .get(key)
                .and_then(Value::as_f64)
                .filter(|n| n.is_finite())
                .unwrap_or(default)
        };
        let text = |key: &str, default: &str| {
            object
                .get(key)
                .and_then(Value::as_str)
                .unwrap_or(default)
                .to_owned()
        };
        Self {
            quick_capture: flag("QuickCapture", d.quick_capture),
            detect_windows: flag("DetectWindows", d.detect_windows),
            detect_controls: flag("DetectControls", d.detect_controls),
            active_monitor_mode: flag("ActiveMonitorMode", d.active_monitor_mode),
            // A percentage: anything outside 0..=100 is clamped
            background_dim_strength: number("BackgroundDimStrength", d.background_dim_strength)
                .clamp(0.0, 100.0),
            right_click: text("RegionCaptureActionRightClick", &d.right_click),
            middle_click: text("RegionCaptureActionMiddleClick", &d.middle_click),
            x1_click: text("RegionCaptureActionX1Click", &d.x1_click),
            x2_click: text("RegionCaptureActionX2Click", &d.x2_click),
            show_info: flag("ShowInfo", d.show_info),
            use_custom_info_text: flag("UseCustomInfoText", d.use_custom_info_text),
            custom_info_text: text("CustomInfoText", &d.custom_info_text),
            show_magnifier: flag("ShowMagnifier", d.show_magnifier),
            use_square_magnifier: flag("UseSquareMagnifier", d.use_square_magnifier),
            // The box stays within what the magnifier maths accepts
            magnifier_size: number("MagnifierSize", d.magnifier_size).clamp(
                sx_capture_math::magnifier::MAGNIFIER_SIZE_MINIMUM,
                sx_capture_math::magnifier::MAGNIFIER_SIZE_MAXIMUM,
            ),
            // A whole count within the maths' limits
            magnifier_pixel_count: (number("MagnifierPixelCount", d.magnifier_pixel_count as f64) as i64)
                .clamp(
                    sx_capture_math::magnifier::MAGNIFIER_PIXEL_COUNT_MINIMUM,
                    sx_capture_math::magnifier::MAGNIFIER_PIXEL_COUNT_MAXIMUM,
                ),
            show_center_crosshair: flag("ShowCenterCrosshair", d.show_center_crosshair),
            show_screen_crosshair: flag("ShowScreenCrosshair", d.show_screen_crosshair),
        }
    }

    /// The four mouse-button actions in the shape the decision maths takes.
    pub fn button_actions(&self) -> RegionActionOptions {
        RegionActionOptions {
            right_click: self.right_click.clone(),
            middle_click: self.middle_click.clone(),
            x1_click: self.x1_click.clone(),
            x2_click: self.x2_click.clone(),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Covers: [F-RGN-17] a missing key takes the original default and a mistyped one is ignored
    #[test]
    fn missing_and_mistyped_keys_take_the_original_defaults() {
        let read =
            RegionCaptureOptions::from_json(&json!({ "QuickCapture": "yes", "BackgroundDimStrength": 250 }));
        // The string is no bool, so the default stays; the percentage is clamped
        assert!(read.quick_capture);
        assert_eq!(read.background_dim_strength, 100.0);
        assert_eq!(
            RegionCaptureOptions::from_json(&Value::Null),
            RegionCaptureOptions::default()
        );
    }

    /// Covers: [F-RGN-17] every option is read by its original key
    #[test]
    fn every_option_is_read_by_its_original_key() {
        let read = RegionCaptureOptions::from_json(&json!({
            "QuickCapture": false, "DetectWindows": false, "ShowMagnifier": false, "MagnifierSize": 10,
            "RegionCaptureActionX1Click": "CaptureLastRegion", "ShowScreenCrosshair": true,
        }));
        assert!(!read.quick_capture && !read.detect_windows && !read.show_magnifier);
        assert!(read.show_screen_crosshair);
        assert_eq!(read.x1_click, "CaptureLastRegion");
        // The box is raised to the minimum the maths accepts
        assert_eq!(read.magnifier_size, 50.0);
    }
}
