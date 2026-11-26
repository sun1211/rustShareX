//! `PermissionInspector`: status and request of OS privacy permissions (architect §7.11).

use crate::error::PlatformResult;

/// A permission the app can need.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PermissionKind {
    /// Screen recording (macOS).
    ScreenRecording,
    /// Accessibility (macOS: window list, input synthesis).
    Accessibility,
    /// Input monitoring (global hotkeys and mouse hooks on macOS).
    InputMonitoring,
    /// Microphone.
    Microphone,
    /// Camera.
    Camera,
}

/// Where a permission stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PermissionStatus {
    /// Allowed.
    Granted,
    /// Refused; only the system settings can change it.
    Denied,
    /// Not asked yet.
    NotDetermined,
    /// This OS has no such permission.
    NotApplicable,
}

/// Reads and requests permissions.
pub trait PermissionInspector: Send + Sync {
    /// Current status without prompting.
    fn status(&self, kind: PermissionKind) -> PlatformResult<PermissionStatus>;
    /// Prompts when `NotDetermined`; returns the status afterwards.
    fn request(&self, kind: PermissionKind) -> PlatformResult<PermissionStatus>;
}
