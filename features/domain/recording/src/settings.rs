//! The recording part of a task's settings, read tolerantly from the effective-settings JSON.
//!
//! Original: `TaskSettings.CaptureSettings` (`ScreenRecord*`, `GIFFPS`, `FFmpegOptions`, `CaptureClientArea`,
//! `CaptureCustomRegion`). The JSON keeps the original's PascalCase names; a missing or mistyped value falls back to
//! the original default (convention §10), so a corrupt file never stops a recording from starting.

use serde_json::Value;
use sx_ffmpeg::FfmpegOptions;
use sx_geometry::{Physical, Rect};
use sx_recording_model::plan::PlanCapture;

/// The settings one recording reads.
#[derive(Clone, Debug)]
pub struct RecordingSettings {
    /// Encoder options (`CaptureSettings.FFmpegOptions`).
    pub options: FfmpegOptions,
    /// What the plan reads.
    pub capture: PlanCapture,
    /// `ScreenRecordAskConfirmationOnAbort`.
    pub confirm_abort: bool,
    /// `CaptureClientArea`.
    pub client_area: bool,
    /// `CaptureCustomRegion`, when it holds a usable rectangle.
    pub custom_region: Option<Rect<Physical>>,
    /// The after-capture window is shown (`AfterCaptureJob` has `ShowAfterCaptureWindow`).
    pub after_capture_window: bool,
    /// The mouse highlighter stays on for the recording (`ScreenRecordMouseHighlighter`).
    pub mouse_highlighter: bool,
}

/// A JSON number or a numeric text, as `f64`.
fn number(section: &Value, key: &str) -> Option<f64> {
    let value = section.get(key)?;
    // The file may hold a number or its text; anything else is junk
    value
        .as_f64()
        .or_else(|| value.as_str().and_then(|t| t.trim().parse().ok()))
}

/// A boolean, or `default` when absent or mistyped.
fn flag(section: &Value, key: &str, default: bool) -> bool {
    section.get(key).and_then(Value::as_bool).unwrap_or(default)
}

/// A number clamped to a range, or `default` when absent, mistyped or not finite.
fn bounded(section: &Value, key: &str, default: f64, low: f64, high: f64) -> f64 {
    // A NaN or infinite value would reach FFmpeg's argv
    number(section, key)
        .filter(|n| n.is_finite())
        .map_or(default, |n| n.clamp(low, high))
}

/// The `{X, Y, Width, Height}` rectangle of the custom region; empty or inverted ones do not count.
fn region(section: &Value) -> Option<Rect<Physical>> {
    let rect = section.get("CaptureCustomRegion")?;
    let (x, y) = (number(rect, "X")?, number(rect, "Y")?);
    let (width, height) = (number(rect, "Width")?, number(rect, "Height")?);
    // A region without area records nothing
    (width > 0.0 && height > 0.0).then(|| Rect::new(x, y, width, height))
}

impl RecordingSettings {
    /// Reads the settings of an effective task-settings document (`null` = all defaults).
    pub fn from_json(settings: &Value) -> Self {
        let empty = Value::Null;
        let capture = settings.get("CaptureSettings").unwrap_or(&empty);
        // The options deserialize with their own defaults; a mistyped object falls back to them
        let options = capture
            .get("FFmpegOptions")
            .and_then(|v| serde_json::from_value::<FfmpegOptions>(v.clone()).ok())
            .unwrap_or_default();
        let defaults = PlanCapture {
            screen_record_fps: 30,
            gif_fps: 15,
            two_pass_encoding: false,
            require_hardware_encoder: true,
            video_bitrate: 10000.0,
            start_delay_enabled: false,
            start_delay: 3.0,
            fixed_duration: false,
            duration: 3.0,
        };
        let plan = PlanCapture {
            screen_record_fps: bounded(
                capture,
                "ScreenRecordFPS",
                f64::from(defaults.screen_record_fps),
                1.0,
                120.0,
            ) as u32,
            gif_fps: bounded(capture, "GIFFPS", f64::from(defaults.gif_fps), 1.0, 30.0) as u32,
            two_pass_encoding: flag(capture, "ScreenRecordTwoPassEncoding", defaults.two_pass_encoding),
            require_hardware_encoder: flag(
                capture,
                "ScreenRecordRequireHardwareEncoder",
                defaults.require_hardware_encoder,
            ),
            video_bitrate: bounded(
                capture,
                "ScreenRecordVideoBitrate",
                defaults.video_bitrate,
                1.0,
                1_000_000.0,
            ),
            start_delay_enabled: flag(
                capture,
                "ScreenRecordStartDelayEnabled",
                defaults.start_delay_enabled,
            ),
            start_delay: bounded(
                capture,
                "ScreenRecordStartDelay",
                defaults.start_delay,
                0.0,
                600.0,
            ),
            fixed_duration: flag(capture, "ScreenRecordFixedDuration", defaults.fixed_duration),
            duration: bounded(capture, "ScreenRecordDuration", defaults.duration, 0.1, 86_400.0),
        };
        Self {
            options,
            capture: plan,
            confirm_abort: flag(capture, "ScreenRecordAskConfirmationOnAbort", false),
            client_area: flag(capture, "CaptureClientArea", false),
            custom_region: region(capture),
            after_capture_window: after_capture_window(settings),
            // Off unless the run's settings ask for it (the original's default)
            mouse_highlighter: flag(capture, "ScreenRecordMouseHighlighter", false),
        }
    }
}

/// True when `AfterCaptureJob` names `ShowAfterCaptureWindow` (the original stores the flags as a comma list).
fn after_capture_window(settings: &Value) -> bool {
    settings
        .get("AfterCaptureJob")
        .and_then(Value::as_str)
        // Each flag is one comma-separated name
        .is_some_and(|flags| flags.split(',').any(|f| f.trim() == "ShowAfterCaptureWindow"))
}

/// The setup bar's draft read from the task settings: every key it commits, the defaults for what is absent.
pub fn setup_capture(settings: &Value) -> sx_recording_model::setup_bar::SetupCapture {
    let empty = Value::Null;
    let capture = settings.get("CaptureSettings").unwrap_or(&empty);
    let d = sx_recording_model::setup_bar::SetupCapture::default();
    // A text key, or the default
    let text = |key: &str, default: String| {
        capture
            .get(key)
            .and_then(Value::as_str)
            .map_or(default, str::to_owned)
    };
    // A whole number key, or the default
    let int = |key: &str, default: i64| number(capture, key).map_or(default, |n| n as i64);
    sx_recording_model::setup_bar::SetupCapture {
        show_bar: flag(capture, "ScreenRecordShowBar", d.show_bar),
        system_audio: flag(capture, "ScreenRecordSystemAudio", d.system_audio),
        system_audio_device_id: text("ScreenRecordSystemAudioDeviceId", d.system_audio_device_id),
        system_audio_gain: number(capture, "ScreenRecordSystemAudioGain").unwrap_or(d.system_audio_gain),
        microphone: flag(capture, "ScreenRecordMicrophone", d.microphone),
        microphone_device_id: text("ScreenRecordMicrophoneDeviceId", d.microphone_device_id),
        microphone_gain: number(capture, "ScreenRecordMicrophoneGain").unwrap_or(d.microphone_gain),
        camera: flag(capture, "ScreenRecordCamera", d.camera),
        camera_device_id: text("ScreenRecordCameraDeviceId", d.camera_device_id),
        camera_resolution: text("ScreenRecordCameraResolution", d.camera_resolution),
        camera_fps: int("ScreenRecordCameraFPS", d.camera_fps),
        camera_position: text("ScreenRecordCameraPosition", d.camera_position),
        camera_shape: text("ScreenRecordCameraShape", d.camera_shape),
        camera_width_percent: int("ScreenRecordCameraWidthPercent", d.camera_width_percent),
        camera_margin: int("ScreenRecordCameraMargin", d.camera_margin),
        require_hardware_encoder: flag(
            capture,
            "ScreenRecordRequireHardwareEncoder",
            d.require_hardware_encoder,
        ),
        video_bitrate: int("ScreenRecordVideoBitrate", d.video_bitrate),
        fps: int("ScreenRecordFPS", d.fps),
        show_cursor: flag(capture, "ScreenRecordShowCursor", d.show_cursor),
        mouse_highlighter: flag(capture, "ScreenRecordMouseHighlighter", d.mouse_highlighter),
        show_timer: flag(capture, "ScreenRecordShowTimer", d.show_timer),
        show_button_labels: flag(capture, "ScreenRecordShowButtonLabels", d.show_button_labels),
        start_delay_enabled: flag(capture, "ScreenRecordStartDelayEnabled", d.start_delay_enabled),
        start_delay: number(capture, "ScreenRecordStartDelay").unwrap_or(d.start_delay),
        fixed_duration: flag(capture, "ScreenRecordFixedDuration", d.fixed_duration),
        duration: number(capture, "ScreenRecordDuration").unwrap_or(d.duration),
    }
}
