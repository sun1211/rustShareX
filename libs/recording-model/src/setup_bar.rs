//! The recorder setup bar's model: the capture settings it edits, how each source (system audio, microphone, camera)
//! reads as available, the device choices of its panels, the start-delay labels, the error line and the commit of the
//! draft back into the task settings. The bar UI only renders this model.
//!
//! Original: `ScreenRecorderBarWindow` + `ScreenRecorderBarSettings`. Ported from: `$TS features/recording/setup-bar.ts`.

use crate::devices::{CatalogDevice, DeviceCatalog, resolve_stored_device};

/// Every capture setting the bar commits (even when the user cancels), by settings key: `ApplyCapture`.
pub const SETUP_CAPTURE_KEYS: [&str; 26] = [
    "ScreenRecordShowBar",
    "ScreenRecordSystemAudio",
    "ScreenRecordSystemAudioDeviceId",
    "ScreenRecordSystemAudioGain",
    "ScreenRecordMicrophone",
    "ScreenRecordMicrophoneDeviceId",
    "ScreenRecordMicrophoneGain",
    "ScreenRecordCamera",
    "ScreenRecordCameraDeviceId",
    "ScreenRecordCameraResolution",
    "ScreenRecordCameraFPS",
    "ScreenRecordCameraPosition",
    "ScreenRecordCameraShape",
    "ScreenRecordCameraWidthPercent",
    "ScreenRecordCameraMargin",
    "ScreenRecordRequireHardwareEncoder",
    "ScreenRecordVideoBitrate",
    "ScreenRecordFPS",
    "ScreenRecordShowCursor",
    "ScreenRecordMouseHighlighter",
    "ScreenRecordShowTimer",
    "ScreenRecordShowButtonLabels",
    "ScreenRecordStartDelayEnabled",
    "ScreenRecordStartDelay",
    "ScreenRecordFixedDuration",
    "ScreenRecordDuration",
];

/// The bar's part of the capture settings.
#[derive(Clone, Debug, PartialEq)]
pub struct SetupCapture {
    /// `ScreenRecordShowBar`.
    pub show_bar: bool,
    /// `ScreenRecordSystemAudio`.
    pub system_audio: bool,
    /// `ScreenRecordSystemAudioDeviceId`.
    pub system_audio_device_id: String,
    /// `ScreenRecordSystemAudioGain`.
    pub system_audio_gain: f64,
    /// `ScreenRecordMicrophone`.
    pub microphone: bool,
    /// `ScreenRecordMicrophoneDeviceId`.
    pub microphone_device_id: String,
    /// `ScreenRecordMicrophoneGain`.
    pub microphone_gain: f64,
    /// `ScreenRecordCamera`.
    pub camera: bool,
    /// `ScreenRecordCameraDeviceId`.
    pub camera_device_id: String,
    /// `ScreenRecordCameraResolution`.
    pub camera_resolution: String,
    /// `ScreenRecordCameraFPS`.
    pub camera_fps: i64,
    /// `ScreenRecordCameraPosition`.
    pub camera_position: String,
    /// `ScreenRecordCameraShape`.
    pub camera_shape: String,
    /// `ScreenRecordCameraWidthPercent`.
    pub camera_width_percent: i64,
    /// `ScreenRecordCameraMargin`.
    pub camera_margin: i64,
    /// `ScreenRecordRequireHardwareEncoder`.
    pub require_hardware_encoder: bool,
    /// `ScreenRecordVideoBitrate`.
    pub video_bitrate: i64,
    /// `ScreenRecordFPS`.
    pub fps: i64,
    /// `ScreenRecordShowCursor`.
    pub show_cursor: bool,
    /// `ScreenRecordMouseHighlighter`.
    pub mouse_highlighter: bool,
    /// `ScreenRecordShowTimer`.
    pub show_timer: bool,
    /// `ScreenRecordShowButtonLabels`.
    pub show_button_labels: bool,
    /// `ScreenRecordStartDelayEnabled`.
    pub start_delay_enabled: bool,
    /// `ScreenRecordStartDelay`.
    pub start_delay: f64,
    /// `ScreenRecordFixedDuration`.
    pub fixed_duration: bool,
    /// `ScreenRecordDuration`.
    pub duration: f64,
}

impl Default for SetupCapture {
    /// The defaults of `createTaskSettingsCapture` (checked against the schema in the tests).
    fn default() -> Self {
        Self {
            show_bar: true,
            system_audio: true,
            system_audio_device_id: String::new(),
            system_audio_gain: 1.0,
            microphone: false,
            microphone_device_id: String::new(),
            microphone_gain: 1.0,
            camera: false,
            camera_device_id: String::new(),
            camera_resolution: "Size1280x720".to_owned(),
            camera_fps: 30,
            camera_position: "BottomRight".to_owned(),
            camera_shape: "Rectangle".to_owned(),
            camera_width_percent: 20,
            camera_margin: 20,
            require_hardware_encoder: true,
            video_bitrate: 10000,
            fps: 30,
            show_cursor: true,
            mouse_highlighter: false,
            show_timer: true,
            show_button_labels: false,
            start_delay_enabled: false,
            start_delay: 3.0,
            fixed_duration: false,
            duration: 3.0,
        }
    }
}

/// Task settings that carry the bar's part: reading it out and writing it back leaves every other key alone.
pub trait SetupCaptureHost {
    /// The bar's part of the capture settings.
    fn setup_capture(&self) -> SetupCapture;
    /// Writes the bar's part back.
    fn set_setup_capture(&mut self, capture: SetupCapture);
}

/// The bar's part of the capture settings: copies exactly the committed keys, nothing else travels to the window.
pub fn pick_setup_capture(host: &impl SetupCaptureHost) -> SetupCapture {
    host.setup_capture()
}

/// `ApplyCapture`: the draft's keys written over the target capture settings.
pub fn apply_setup_capture(target: &mut impl SetupCaptureHost, draft: &SetupCapture) {
    target.set_setup_capture(draft.clone());
}

/// The start-delay presets of the split button's menu (1..5 seconds).
pub const START_DELAY_PRESETS: [u32; 5] = [1, 2, 3, 4, 5];

/// `StartDelayLabel`.
pub fn start_delay_label(delay: f64) -> String {
    // The presets have their own words; any other value prints up to two decimals
    // One second is singular
    if delay == 1.0 {
        return "1 second".to_owned();
    }
    // The other presets are whole numbers of seconds
    if START_DELAY_PRESETS.iter().any(|p| f64::from(*p) == delay) {
        return format!("{delay} seconds");
    }
    // `Number(delay.toFixed(2))`: two decimals with the trailing zeros dropped
    let fixed = format!("{delay:.2}");
    let trimmed = fixed.trim_end_matches('0').trim_end_matches('.');
    format!("{trimmed} seconds")
}

/// The second tooltip line of the Start delay toggle: the delay, or "Off".
pub fn start_delay_tooltip(capture: &SetupCapture) -> String {
    // The delay only counts when the toggle is on
    if capture.start_delay_enabled {
        start_delay_label(capture.start_delay)
    } else {
        "Off".to_owned()
    }
}

/// The three sources of the bar, in toolbar order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupSourceKind {
    /// System audio.
    SystemAudio,
    /// Microphone.
    Microphone,
    /// Camera.
    Camera,
}

/// The wording of one source: `AddSource`.
struct SourceSpec {
    label: &'static str,
    default_label: &'static str,
    unavailable_label: &'static str,
}

/// The texts of a source.
fn spec(kind: SetupSourceKind) -> SourceSpec {
    match kind {
        SetupSourceKind::SystemAudio => SourceSpec {
            label: "System audio",
            default_label: "Default output device",
            unavailable_label: "Unavailable output device",
        },
        SetupSourceKind::Microphone => SourceSpec {
            label: "Microphone",
            default_label: "Default microphone",
            unavailable_label: "Unavailable microphone",
        },
        SetupSourceKind::Camera => SourceSpec {
            label: "Camera",
            default_label: "First available camera",
            unavailable_label: "Camera unavailable",
        },
    }
}

/// The name the OS system-audio helper records under when no loopback device is listed (macOS ScreenCaptureKit).
pub const SYSTEM_AUDIO_HELPER_NAME: &str = "System output";

/// One entry of a panel's device combo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupDeviceChoice {
    /// The stored id (empty = the default).
    pub id: String,
    /// The text shown.
    pub name: String,
}

/// How a source reads in the bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupSourceView {
    /// Which source.
    pub kind: SetupSourceKind,
    /// The toolbar label.
    pub label: &'static str,
    /// The source is on.
    pub enabled: bool,
    /// The selected device (or the default) can be recorded.
    pub available: bool,
    /// The toggle can be clicked: when the source is on (to turn it off) or available.
    pub toggle_enabled: bool,
    /// The tooltip's second line: the device that will be recorded or the unavailable label.
    pub device_name: String,
    /// The text of an unavailable source.
    pub unavailable_label: &'static str,
    /// The default entry first, then the devices by name, then the stored device when it is gone.
    pub choices: Vec<SetupDeviceChoice>,
    /// The stored device id.
    pub selected: String,
}

/// `RefreshSource` + `UpdateSource` + the panel's `Refresh` for one source. `helper` says the OS can record system
/// audio without a listed device, which then counts as the default output device.
pub fn setup_source_view(
    kind: SetupSourceKind,
    capture: &SetupCapture,
    catalog: Option<&DeviceCatalog>,
    helper: bool,
) -> SetupSourceView {
    let spec = spec(kind);
    // Each source reads its own devices, stored id and on/off flag
    let (devices, selected, enabled): (&[CatalogDevice], &str, bool) = match kind {
        SetupSourceKind::SystemAudio => (
            catalog.map_or(&[], |c| c.system_audio.as_slice()),
            &capture.system_audio_device_id,
            capture.system_audio,
        ),
        SetupSourceKind::Microphone => (
            catalog.map_or(&[], |c| c.microphones.as_slice()),
            &capture.microphone_device_id,
            capture.microphone,
        ),
        SetupSourceKind::Camera => (
            catalog.map_or(&[], |c| c.cameras.as_slice()),
            &capture.camera_device_id,
            capture.camera,
        ),
    };
    // The default is the first listed device; system audio falls back to the OS helper when it exists
    let resolved_default: Option<&str> = match devices.first() {
        Some(d) => Some(d.name.as_str()),
        None if kind == SetupSourceKind::SystemAudio && helper => Some(SYSTEM_AUDIO_HELPER_NAME),
        None => None,
    };
    let status = resolve_stored_device(devices, selected);
    let nothing_stored = selected.trim().is_empty();
    // Nothing stored: available when there is a default; a stored device must be attached
    let available = if nothing_stored {
        resolved_default.is_some()
    } else {
        status.device.is_some()
    };
    // The tooltip names the default device, or the stored one when it is attached
    let device_name = if nothing_stored {
        resolved_default.unwrap_or(spec.unavailable_label).to_owned()
    } else {
        status
            .device
            .as_ref()
            .map_or(spec.unavailable_label, |d| d.name.as_str())
            .to_owned()
    };
    // The camera without devices says so; the others name the default device or its absence
    let default_entry = match resolved_default {
        Some(name) => format!("{} ({name})", spec.default_label),
        None if kind == SetupSourceKind::Camera => "No cameras detected".to_owned(),
        None => format!("{} ({})", spec.default_label, spec.unavailable_label),
    };
    // Devices by name, case-insensitive
    let mut sorted: Vec<&CatalogDevice> = devices.iter().collect();
    sorted.sort_by_key(|d| d.name.to_lowercase());
    let mut choices = vec![SetupDeviceChoice {
        id: String::new(),
        name: default_entry,
    }];
    choices.extend(sorted.iter().map(|d| SetupDeviceChoice {
        id: d.id.clone(),
        name: d.name.clone(),
    }));
    // A stored device that is gone stays selectable under the unavailable label
    if !choices.iter().any(|c| c.id == selected) {
        choices.push(SetupDeviceChoice {
            id: selected.to_owned(),
            name: spec.unavailable_label.to_owned(),
        });
    }
    SetupSourceView {
        kind,
        label: spec.label,
        enabled,
        available,
        toggle_enabled: enabled || available,
        device_name,
        unavailable_label: spec.unavailable_label,
        choices,
        selected: selected.to_owned(),
    }
}

/// `ValidateSources`: the first source that is on but cannot be recorded names the error line and disables Record.
pub fn setup_error(views: &[SetupSourceView]) -> Option<&'static str> {
    views
        .iter()
        .find(|v| v.enabled && !v.available)
        .map(|v| v.unavailable_label)
}

/// The toggle's click: turning a source on only sticks when it is available.
pub fn toggle_setup_source(capture: &SetupCapture, view: &SetupSourceView, on: bool) -> SetupCapture {
    let mut next = capture.clone();
    let value = on && view.available;
    // The source's own flag takes the value
    match view.kind {
        SetupSourceKind::SystemAudio => next.system_audio = value,
        SetupSourceKind::Microphone => next.microphone = value,
        SetupSourceKind::Camera => next.camera = value,
    }
    next
}

/// The device setting a source panel's combo writes.
pub fn set_setup_device(capture: &SetupCapture, kind: SetupSourceKind, id: &str) -> SetupCapture {
    let mut next = capture.clone();
    // The source's own device key takes the id
    match kind {
        SetupSourceKind::SystemAudio => next.system_audio_device_id = id.to_owned(),
        SetupSourceKind::Microphone => next.microphone_device_id = id.to_owned(),
        SetupSourceKind::Camera => next.camera_device_id = id.to_owned(),
    }
    next
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::MediaDeviceKind;
    use sx_contracts::os::Os;

    fn catalog(microphones: Vec<CatalogDevice>) -> DeviceCatalog {
        DeviceCatalog {
            platform: Os::Macos,
            microphones,
            system_audio: vec![],
            cameras: vec![],
            screens: vec![],
        }
    }

    fn mic(id: &str) -> CatalogDevice {
        CatalogDevice {
            id: id.into(),
            name: id.into(),
            kind: MediaDeviceKind::Microphone,
            index: None,
        }
    }

    fn names(view: &SetupSourceView) -> Vec<&str> {
        view.choices.iter().map(|c| c.name.as_str()).collect()
    }

    /// Covers: [F-REC-21], [S-REC-02]
    // Ported: setup-bar.test.ts "start-delay labels: presets in words, others with up to two decimals, Off when disabled"
    #[test]
    fn start_delay_labels_and_tooltip() {
        // Scenario: presets, a fraction, and the toggle off and on
        assert_eq!(
            [1.0, 2.0, 5.0].map(start_delay_label),
            ["1 second", "2 seconds", "5 seconds"]
        );
        assert_eq!(start_delay_label(2.5), "2.5 seconds");
        assert_eq!(start_delay_label(2.0 / 3.0), "0.67 seconds");
        assert_eq!(start_delay_label(7.0), "7 seconds");
        let off = SetupCapture {
            start_delay_enabled: false,
            start_delay: 3.0,
            ..SetupCapture::default()
        };
        let on = SetupCapture {
            start_delay_enabled: true,
            ..off.clone()
        };
        assert_eq!(
            (start_delay_tooltip(&off), start_delay_tooltip(&on)),
            ("Off".to_owned(), "3 seconds".to_owned())
        );
    }

    /// Covers: [F-REC-21], [S-REC-02]
    // Ported: setup-bar.test.ts "a source with a default device is available; the combo lists the default first, ..."
    #[test]
    fn a_source_with_a_default_device_is_available_and_the_combo_sorts_by_name() {
        // Scenario: two microphones listed out of order, nothing stored
        let view = setup_source_view(
            SetupSourceKind::Microphone,
            &SetupCapture::default(),
            Some(&catalog(vec![mic("Zeta"), mic("alpha")])),
            false,
        );
        assert_eq!(
            (view.available, view.toggle_enabled, view.enabled),
            (true, true, false)
        );
        assert_eq!((view.device_name.as_str(), view.selected.as_str()), ("Zeta", ""));
        assert_eq!(names(&view), ["Default microphone (Zeta)", "alpha", "Zeta"]);
    }

    /// Covers: [F-REC-21], [S-REC-02]
    // Ported: setup-bar.test.ts "a stored device that is gone stays selectable as unavailable and ... blocks Record"
    #[test]
    fn a_gone_stored_device_stays_selectable_and_blocks_record_until_the_default_is_picked() {
        // Scenario: the stored microphone is unplugged and the microphone is on
        let draft = SetupCapture {
            microphone: true,
            microphone_device_id: "USB Mic".into(),
            ..SetupCapture::default()
        };
        let cat = catalog(vec![mic("Built-in")]);
        let view = setup_source_view(SetupSourceKind::Microphone, &draft, Some(&cat), false);
        assert_eq!((view.available, view.toggle_enabled), (false, true));
        assert_eq!(view.device_name, "Unavailable microphone");
        assert_eq!(
            view.choices.last(),
            Some(&SetupDeviceChoice {
                id: "USB Mic".into(),
                name: "Unavailable microphone".into()
            })
        );
        assert_eq!(setup_error(&[view]), Some("Unavailable microphone"));
        // Picking the default again clears the error
        let fixed = set_setup_device(&draft, SetupSourceKind::Microphone, "");
        assert_eq!(
            setup_error(&[setup_source_view(
                SetupSourceKind::Microphone,
                &fixed,
                Some(&cat),
                false
            )]),
            None
        );
    }

    /// Covers: [F-REC-21], [S-REC-02]
    // Ported: setup-bar.test.ts "without devices: the camera says none are detected; system audio counts the OS helper ..."
    #[test]
    fn without_devices_the_camera_says_none_and_system_audio_counts_the_helper() {
        let cap = SetupCapture::default();
        let cat = catalog(vec![]);
        // 1. With no devices every source reports itself unavailable
        let camera = setup_source_view(SetupSourceKind::Camera, &cap, Some(&cat), false);
        assert_eq!(camera.choices[0].name, "No cameras detected");
        assert_eq!((camera.available, camera.toggle_enabled), (false, false));
        let system = setup_source_view(SetupSourceKind::SystemAudio, &cap, Some(&cat), false);
        assert_eq!(
            system.choices[0].name,
            "Default output device (Unavailable output device)"
        );
        // 2. The OS helper makes system audio available as "System output"
        let helped = setup_source_view(SetupSourceKind::SystemAudio, &cap, Some(&cat), true);
        assert_eq!(
            (helped.available, helped.device_name.as_str()),
            (true, "System output")
        );
    }

    /// A task-settings stand-in with a key outside the bar.
    #[derive(Clone)]
    struct Target {
        capture: SetupCapture,
        two_pass: bool,
    }

    impl SetupCaptureHost for Target {
        fn setup_capture(&self) -> SetupCapture {
            self.capture.clone()
        }
        fn set_setup_capture(&mut self, capture: SetupCapture) {
            self.capture = capture;
        }
    }

    /// Covers: [F-REC-21], [S-REC-02]
    // Ported: setup-bar.test.ts "turning a source on only sticks when it can be recorded; the commit copies exactly the bar's keys"
    #[test]
    fn a_source_turns_on_only_when_recordable_and_the_commit_keeps_other_keys() {
        let cap = SetupCapture::default();
        let camera = setup_source_view(SetupSourceKind::Camera, &cap, Some(&catalog(vec![])), false);
        assert!(!toggle_setup_source(&cap, &camera, true).camera);
        let mic_view = setup_source_view(
            SetupSourceKind::Microphone,
            &cap,
            Some(&catalog(vec![mic("Mic")])),
            false,
        );
        assert!(toggle_setup_source(&cap, &mic_view, true).microphone);
        // Keys outside the bar (two-pass) are not touched by the commit
        let mut target = Target {
            capture: cap.clone(),
            two_pass: true,
        };
        let draft = SetupCapture {
            fps: 24,
            ..pick_setup_capture(&target)
        };
        apply_setup_capture(&mut target, &draft);
        assert_eq!((target.capture.fps, target.two_pass), (24, true));
    }

    /// Covers: [F-REC-21], [S-REC-02]
    // The key list and the defaults are the schema's (the original's ApplyCapture and constructor).
    #[test]
    fn the_keys_and_defaults_match_the_settings_schema() {
        let class = sx_config::class("TaskSettingsCapture").expect("class exists");
        // Every committed key is a field of the capture settings
        for key in SETUP_CAPTURE_KEYS {
            assert!(
                class.fields.iter().any(|f| f.key == key),
                "{key} missing in the schema"
            );
        }
        // The defaults equal the schema's for the numeric and boolean keys
        let default = |key: &str| class.fields.iter().find(|f| f.key == key).map(|f| f.default);
        let d = SetupCapture::default();
        assert_eq!(
            default("ScreenRecordShowBar"),
            Some(sx_config::Def::Bool(d.show_bar))
        );
        assert_eq!(
            default("ScreenRecordVideoBitrate"),
            Some(sx_config::Def::Int(d.video_bitrate))
        );
        assert_eq!(
            default("ScreenRecordCameraMargin"),
            Some(sx_config::Def::Int(d.camera_margin))
        );
        assert_eq!(
            default("ScreenRecordStartDelay"),
            Some(sx_config::Def::Float(d.start_delay))
        );
        assert_eq!(
            default("ScreenRecordCameraResolution"),
            Some(sx_config::Def::Str("Size1280x720"))
        );
    }
}
