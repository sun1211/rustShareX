//! Hotkey registration status.

use crate::ids::WorkflowId;
use serde::{Deserialize, Serialize};

/// Whether global hotkeys work and which workflows failed to register.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HotkeyStatus {
    /// False when the user disabled hotkeys.
    pub enabled: bool,
    /// Workflows whose hotkey could not be registered.
    pub failed: Vec<WorkflowId>,
}
