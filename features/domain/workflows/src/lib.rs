//! The `workflows` feature: the workflow list (hotkey + task settings) and its edits (architect §5.5, plan R4-04).
//!
//! Original: `HotkeySettings`, `HotkeyManager` list handling, the workflows menu. Ported from:
//! `$TS packages/core/src/services/workflow-service.ts`. The list is loaded from the `HotkeysConfig` by the settings
//! feature (`workflows.load`); every change asks the hotkeys feature to register again by command id
//! (`hotkeys.update`), because features never call each other. No UI here.

pub mod commands;
pub mod rules;
pub mod state;

pub use state::WorkflowsState;

use sx_config::platform::Platform;
use sx_kernel::{Feature, FeatureKind, InstallError, Installer};

/// The feature.
pub struct Workflows {
    platform: Platform,
}

impl Workflows {
    /// Workflows whose "reset to defaults" builds the default list of `platform`.
    pub fn new(platform: Platform) -> Self {
        Self { platform }
    }
}

impl Feature for Workflows {
    fn id(&self) -> &'static str {
        "workflows"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // The list the settings page and the menu read.
        ins.slice(true, WorkflowsState::new(self.platform))?;
        // Which task settings the task window edits.
        ins.slice(true, state::TaskTarget::default())?;
        commands::install(ins)
    }
}
