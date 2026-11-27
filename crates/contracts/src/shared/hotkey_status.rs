//! Hotkey registration status.

use crate::ids::WorkflowId;
use serde::{Deserialize, Serialize};

/// How one workflow's hotkey registration ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HotkeyOutcome {
    /// Active.
    Registered,
    /// The registration failed (in use, refused, invalid or unsupported).
    Failed,
    /// No hotkey to register.
    NotConfigured,
}

/// Whether global hotkeys work and which workflows failed to register.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HotkeyStatus {
    /// False when the user disabled hotkeys.
    pub enabled: bool,
    /// Workflows whose hotkey could not be registered.
    pub failed: Vec<WorkflowId>,
    /// The outcome per workflow position, for the hotkey settings window.
    pub outcomes: Vec<HotkeyOutcome>,
}
