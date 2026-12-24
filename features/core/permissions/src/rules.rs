//! Pure checklist rules: statuses, rows, onboarding.
//! Ported from: `$TS packages/core/src/services/permission-service.ts` (`statusOf`, `permissionItems`, `hotkeysItem`,
//! `checklist`, `shouldShowOnboarding`).

use serde::{Deserialize, Serialize};
use sx_contracts::os::Os;
use sx_platform::permissions::{PermissionKind, PermissionStatus};

/// A permission by the name the UI and the `$TS` ids use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PermissionName {
    /// Screen recording.
    ScreenRecording,
    /// Accessibility.
    Accessibility,
    /// Input monitoring.
    InputMonitoring,
    /// Microphone.
    Microphone,
    /// Camera.
    Camera,
}

/// The five permissions, in the design's display order.
pub const ALL_PERMISSIONS: [PermissionName; 5] = [
    PermissionName::ScreenRecording,
    PermissionName::Accessibility,
    PermissionName::InputMonitoring,
    PermissionName::Microphone,
    PermissionName::Camera,
];

impl PermissionName {
    /// The id used in checklist rows: `screen-recording`.
    pub fn slug(self) -> &'static str {
        match self {
            Self::ScreenRecording => "screen-recording",
            Self::Accessibility => "accessibility",
            Self::InputMonitoring => "input-monitoring",
            Self::Microphone => "microphone",
            Self::Camera => "camera",
        }
    }

    /// The platform's kind.
    pub fn kind(self) -> PermissionKind {
        match self {
            Self::ScreenRecording => PermissionKind::ScreenRecording,
            Self::Accessibility => PermissionKind::Accessibility,
            Self::InputMonitoring => PermissionKind::InputMonitoring,
            Self::Microphone => PermissionKind::Microphone,
            Self::Camera => PermissionKind::Camera,
        }
    }

    /// The macOS privacy pane of this permission.
    pub fn pane_url(self) -> &'static str {
        // One pane per permission.
        match self {
            Self::ScreenRecording => {
                "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture"
            }
            Self::Accessibility => {
                "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
            }
            Self::InputMonitoring => {
                "x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent"
            }
            Self::Microphone => "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone",
            Self::Camera => "x-apple.systempreferences:com.apple.preference.security?Privacy_Camera",
        }
    }
}

/// What the inspector reported for one permission.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Reading {
    /// Allowed.
    Granted,
    /// Refused.
    Denied,
    /// Not asked yet.
    NotDetermined,
    /// This OS has no such permission.
    NotApplicable,
    /// The inspector could not tell (an error).
    Unknown,
}

impl Reading {
    /// From a platform answer.
    pub fn of(status: PermissionStatus) -> Self {
        match status {
            PermissionStatus::Granted => Self::Granted,
            PermissionStatus::Denied => Self::Denied,
            PermissionStatus::NotDetermined => Self::NotDetermined,
            PermissionStatus::NotApplicable => Self::NotApplicable,
        }
    }
}

/// Row status.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ChecklistStatus {
    /// Fine.
    Granted,
    /// Blocks something.
    Missing,
    /// Cannot be verified or partly failed.
    Warning,
    /// Not needed now.
    NotNeeded,
}

/// What a row is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ChecklistKind {
    /// An OS permission.
    Permission,
    /// FFmpeg.
    Ffmpeg,
    /// Global hotkeys.
    Hotkeys,
}

/// One row of the checklist.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ChecklistItem {
    /// `permission:<name>`, `ffmpeg`, `hotkeys`.
    pub id: String,
    /// What it is about.
    pub kind: ChecklistKind,
    /// Its status.
    pub status: ChecklistStatus,
    /// Extra text: the FFmpeg path and version, the count of failed hotkeys. Not in `state.inspect` (a path).
    #[serde(skip)]
    pub detail: Option<String>,
    /// The fix button opens an OS page.
    pub can_open_settings: bool,
}

/// FFmpeg as the lookup found it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FfmpegInfo {
    /// A usable FFmpeg exists.
    pub found: bool,
    /// Where.
    #[serde(default)]
    pub path: Option<String>,
    /// Which version.
    #[serde(default)]
    pub version: Option<String>,
}

/// What the checklist needs besides the OS readings.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Inputs {
    /// Hotkeys that failed to register.
    #[serde(default)]
    pub failed_hotkeys: u32,
    /// The FFmpeg lookup, once the FFmpeg service exists.
    #[serde(default)]
    pub ffmpeg: Option<FfmpegInfo>,
    /// The recorder uses the microphone.
    #[serde(default)]
    pub needs_microphone: bool,
    /// The recorder uses the camera.
    #[serde(default)]
    pub needs_camera: bool,
}

impl Inputs {
    /// Microphone and camera only matter when the recorder uses them.
    pub fn not_needed(&self, name: PermissionName) -> bool {
        match name {
            PermissionName::Microphone => !self.needs_microphone,
            PermissionName::Camera => !self.needs_camera,
            PermissionName::ScreenRecording
            | PermissionName::Accessibility
            | PermissionName::InputMonitoring => false,
        }
    }
}

/// Reading → row status; "unknown" cannot be verified so it is shown as a warning.
pub fn status_of(reading: Reading) -> ChecklistStatus {
    match reading {
        Reading::Granted => ChecklistStatus::Granted,
        Reading::NotApplicable => ChecklistStatus::NotNeeded,
        Reading::Unknown => ChecklistStatus::Warning,
        Reading::Denied | Reading::NotDetermined => ChecklistStatus::Missing,
    }
}

/// Permissions that apply to this OS, in display order: only macOS has the set.
pub fn applicable(os: Os) -> &'static [PermissionName] {
    match os {
        Os::Macos => &ALL_PERMISSIONS,
        Os::Windows | Os::Linux => &[],
    }
}

/// The permission rows for `os`; `readings` holds what the inspector said (absent counts as unknown).
pub fn permission_rows(
    os: Os,
    readings: &[(PermissionName, Reading)],
    inputs: &Inputs,
) -> Vec<ChecklistItem> {
    let mut rows = Vec::new();
    // One row per applicable permission, in the design's order.
    for name in applicable(os) {
        // Microphone and camera are not asked about when the recorder does not use them.
        let (status, can_open) = if inputs.not_needed(*name) {
            (ChecklistStatus::NotNeeded, false)
        } else {
            let reading = readings
                .iter()
                .find(|(n, _)| n == name)
                .map_or(Reading::Unknown, |(_, r)| *r);
            (status_of(reading), reading != Reading::NotApplicable)
        };
        rows.push(ChecklistItem {
            id: format!("permission:{}", name.slug()),
            kind: ChecklistKind::Permission,
            status,
            detail: None,
            can_open_settings: can_open,
        });
    }
    rows
}

/// The global hotkeys row: failed registrations are listed with their count.
pub fn hotkeys_row(failed: u32) -> ChecklistItem {
    ChecklistItem {
        id: "hotkeys".to_owned(),
        kind: ChecklistKind::Hotkeys,
        // Any failed registration is a warning.
        status: if failed == 0 {
            ChecklistStatus::Granted
        } else {
            ChecklistStatus::Warning
        },
        detail: (failed != 0).then(|| failed.to_string()),
        can_open_settings: false,
    }
}

/// The whole checklist: permissions, FFmpeg when the lookup exists, hotkeys.
pub fn build_checklist(
    os: Os,
    readings: &[(PermissionName, Reading)],
    inputs: &Inputs,
) -> Vec<ChecklistItem> {
    let mut items = permission_rows(os, readings, inputs);
    // The FFmpeg row appears once the lookup exists.
    if let Some(ffmpeg) = &inputs.ffmpeg {
        // Found: path and version joined by a space, whichever exist.
        let detail = ffmpeg.found.then(|| {
            [ffmpeg.path.as_deref(), ffmpeg.version.as_deref()]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" ")
        });
        items.push(ChecklistItem {
            id: "ffmpeg".to_owned(),
            kind: ChecklistKind::Ffmpeg,
            // A lookup that found nothing is missing.
            status: if ffmpeg.found {
                ChecklistStatus::Granted
            } else {
                ChecklistStatus::Missing
            },
            detail,
            can_open_settings: false,
        });
    }
    items.push(hotkeys_row(inputs.failed_hotkeys));
    items
}

/// The onboarding window opens at start-up while a permission is not granted, and once for anything that cannot be
/// verified (macOS) or a failed hotkey (the only thing Windows can show).
pub fn should_show_onboarding(items: &[ChecklistItem], done: bool) -> bool {
    // FFmpeg never decides: only permissions and hotkeys do.
    let relevant: Vec<&ChecklistItem> = items.iter().filter(|i| i.kind != ChecklistKind::Ffmpeg).collect();
    // A permission that is not granted blocks capture: the window comes back at every start, marker or not.
    if relevant
        .iter()
        .any(|i| i.kind == ChecklistKind::Permission && i.status == ChecklistStatus::Missing)
    {
        // Reopen now.
        return true;
    }
    // Anything else is shown once; the marker is written when the user continues or skips.
    if done {
        return false;
    }
    relevant
        .iter()
        .any(|i| i.status == ChecklistStatus::Missing || i.status == ChecklistStatus::Warning)
}

/// A Studio recording on macOS would have no clicks: the mouse can be listened to with Accessibility or with Input Monitoring, and
/// neither is granted. A reading the system does not give is no reason to ask.
pub fn studio_misses_clicks(os: Os, accessibility: Reading, input_monitoring: Reading) -> bool {
    let missing = |reading| status_of(reading) == ChecklistStatus::Missing;
    os == Os::Macos && missing(accessibility) && missing(input_monitoring)
}
