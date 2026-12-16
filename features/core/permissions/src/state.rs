//! State of the permissions feature.

use crate::rules::{ChecklistItem, FfmpegInfo, Inputs, PermissionName};
use serde::{Serialize, Serializer};
use std::sync::Arc;
use sx_contracts::os::Os;
use sx_platform::launcher::Launcher;
use sx_platform::permissions::PermissionInspector;

/// What the onboarding window and the tray read.
#[derive(Clone, Debug, Serialize)]
pub struct PermissionsState {
    /// The OS the checklist was built for.
    pub os: Os,
    /// What the checklist was built from besides the OS readings.
    pub inputs: Inputs,
    /// The rows.
    pub items: Vec<ChecklistItem>,
    /// The user continued or skipped onboarding once.
    pub onboarding_done: bool,
    /// The onboarding window should open at start-up.
    pub show_onboarding: bool,
    /// Counts changes, so a window knows to redraw.
    pub revision: u64,
}

impl Default for PermissionsState {
    fn default() -> Self {
        Self {
            // Replaced by the first refresh.
            os: Os::Windows,
            inputs: Inputs::default(),
            items: Vec::new(),
            onboarding_done: false,
            show_onboarding: false,
            revision: 0,
        }
    }
}

/// Looks FFmpeg up (`$TS` `permission-service.ts` `ffmpeg()` hook); asked at every read of the checklist.
pub type FfmpegLookup = Arc<dyn Fn() -> FfmpegInfo + Send + Sync>;

/// The OS handles, reachable from commands through a slice. Never written.
#[derive(Clone)]
pub struct PermissionsEnv {
    /// Reads and requests permissions.
    pub inspector: Arc<dyn PermissionInspector>,
    /// Opens the OS pages.
    pub launcher: Arc<dyn Launcher>,
    /// The FFmpeg lookup of the composition; without one the checklist has no FFmpeg row.
    pub ffmpeg: Option<FfmpegLookup>,
}

impl Serialize for PermissionsEnv {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Nothing worth inspecting.
        serializer.serialize_unit()
    }
}

/// The permission names a request at start-up covers: the two the capture needs.
pub const STARTUP_PERMISSIONS: [PermissionName; 2] =
    [PermissionName::ScreenRecording, PermissionName::Accessibility];
