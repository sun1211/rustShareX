//! The capture-relevant part of a task's settings, read tolerantly from the effective-settings JSON.
//!
//! Original: `TaskSettings` (`CaptureSettings`, `GeneralSettings`, `ImageSettings`, `AdvancedSettings`). Ported from:
//! `$TS` `parseCustomRegion` and the `TaskSettings` reads of `capture-service.ts`. The JSON keeps the original's
//! PascalCase names; anything missing or of the wrong type falls back to the original default (convention §10).

use crate::overlay::options::RegionCaptureOptions;
use serde_json::Value;
use sx_contracts::flags::AfterCaptureTasks;
use sx_geometry::{Physical, Rect};
use sx_pipeline_plan::{decode_after_capture, decode_after_capture_mask};

/// Longest screenshot delay honoured, in seconds (a corrupt file must not freeze a job for days).
pub const MAX_DELAY_SECONDS: f64 = 600.0;

/// The settings one capture run reads.
#[derive(Clone, Debug, PartialEq)]
pub struct CaptureSettings {
    /// `CaptureSettings.ShowCursor`.
    pub show_cursor: bool,
    /// `CaptureSettings.ScreenshotDelay` in seconds.
    pub screenshot_delay: f64,
    /// `CaptureSettings.CaptureTransparent`.
    pub capture_transparent: bool,
    /// `CaptureSettings.CaptureClientArea`.
    pub capture_client_area: bool,
    /// `CaptureSettings.CaptureAutoHideDesktopIcons`.
    pub auto_hide_desktop_icons: bool,
    /// `CaptureSettings.CaptureCustomRegion`, when it holds a usable rectangle.
    pub custom_region: Option<Rect<Physical>>,
    /// `CaptureSettings.CaptureCustomWindow` (the title to find).
    pub custom_window: String,
    /// `CaptureSettings.RegionCaptureOptions.ActiveMonitorMode`.
    pub active_monitor_mode: bool,
    /// `CaptureSettings.RegionCaptureOptions`: what the region overlay obeys.
    pub region: RegionCaptureOptions,
    /// `GeneralSettings.ToastWindowAutoHide`.
    pub toast_auto_hide: bool,
    /// `GeneralSettings.PlaySoundAfterCapture`.
    pub play_sound: bool,
    /// `ImageSettings.ImageEffectOnlyRegionCapture`.
    pub image_effect_only_region: bool,
    /// `AdvancedSettings.RegionCaptureDisableAnnotation`.
    pub disable_annotation: bool,
    /// `AfterCaptureJob`.
    pub after_capture: AfterCaptureTasks,
}

impl Default for CaptureSettings {
    fn default() -> Self {
        Self {
            show_cursor: true,
            screenshot_delay: 0.0,
            capture_transparent: false,
            capture_client_area: false,
            auto_hide_desktop_icons: false,
            custom_region: None,
            custom_window: String::new(),
            active_monitor_mode: false,
            region: RegionCaptureOptions::default(),
            toast_auto_hide: true,
            play_sound: true,
            image_effect_only_region: false,
            disable_annotation: false,
            after_capture: AfterCaptureTasks::empty(),
        }
    }
}

/// `value[key]` as a bool, or `default` when absent or of another type.
fn flag(value: &Value, key: &str, default: bool) -> bool {
    value.get(key).and_then(Value::as_bool).unwrap_or(default)
}

/// `CaptureCustomRegion` is stored as a .NET `Rectangle` (`X`, `Y`, `Width`, `Height`); lower-case keys are accepted
/// too. `None` unless all four are numbers and the rectangle has an area.
pub fn parse_custom_region(stored: &Value) -> Option<Rect<Physical>> {
    // Only objects carry a rectangle.
    let object = stored.as_object()?;
    // One number by its original key, else its lower-case key.
    let pick = |upper: &str, lower: &str| -> Option<f64> {
        object
            .get(upper)
            .and_then(Value::as_f64)
            .or_else(|| object.get(lower).and_then(Value::as_f64))
    };
    let (x, y) = (pick("X", "x")?, pick("Y", "y")?);
    let (width, height) = (pick("Width", "width")?, pick("Height", "height")?);
    // An empty or non-finite rectangle captures nothing.
    if !(x.is_finite() && y.is_finite() && width.is_finite() && height.is_finite())
        || width <= 0.0
        || height <= 0.0
    {
        // An empty rectangle is no region.
        return None;
    }
    Some(Rect::new(x, y, width, height))
}

impl CaptureSettings {
    /// Reads the settings from the effective task settings; junk or missing values take the defaults.
    pub fn from_json(task: &Value) -> Self {
        let d = Self::default();
        let capture = task.get("CaptureSettings").unwrap_or(&Value::Null);
        let general = task.get("GeneralSettings").unwrap_or(&Value::Null);
        let image = task.get("ImageSettings").unwrap_or(&Value::Null);
        let advanced = task.get("AdvancedSettings").unwrap_or(&Value::Null);
        // The flags are stored as text ("A, B") or as a numeric mask.
        let after_capture = match task.get("AfterCaptureJob") {
            Some(Value::String(text)) => decode_after_capture(text),
            Some(Value::Number(n)) => n.as_u64().map_or(d.after_capture, decode_after_capture_mask),
            _ => d.after_capture,
        };
        Self {
            show_cursor: flag(capture, "ShowCursor", d.show_cursor),
            // A negative, non-finite or absurd delay is clamped.
            screenshot_delay: capture
                .get("ScreenshotDelay")
                .and_then(Value::as_f64)
                .filter(|s| s.is_finite())
                .map_or(d.screenshot_delay, |s| s.clamp(0.0, MAX_DELAY_SECONDS)),
            capture_transparent: flag(capture, "CaptureTransparent", d.capture_transparent),
            capture_client_area: flag(capture, "CaptureClientArea", d.capture_client_area),
            auto_hide_desktop_icons: flag(capture, "CaptureAutoHideDesktopIcons", d.auto_hide_desktop_icons),
            custom_region: capture.get("CaptureCustomRegion").and_then(parse_custom_region),
            custom_window: capture
                .get("CaptureCustomWindow")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            active_monitor_mode: capture
                .get("RegionCaptureOptions")
                .is_some_and(|o| flag(o, "ActiveMonitorMode", false)),
            region: capture
                .get("RegionCaptureOptions")
                .map_or_else(RegionCaptureOptions::default, RegionCaptureOptions::from_json),
            toast_auto_hide: flag(general, "ToastWindowAutoHide", d.toast_auto_hide),
            play_sound: flag(general, "PlaySoundAfterCapture", d.play_sound),
            image_effect_only_region: flag(image, "ImageEffectOnlyRegionCapture", d.image_effect_only_region),
            disable_annotation: flag(advanced, "RegionCaptureDisableAnnotation", d.disable_annotation),
            after_capture,
        }
    }
}
