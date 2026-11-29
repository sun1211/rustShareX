//! The integration service: lists the integrations of the OS with their live state and toggles them.
//!
//! Original: `IntegrationHelpers` (flow 18 §3-5). Ported from: `$TS packages/core/src/services/integration-service.ts`.
//! File types are registered again at start-up unless the app is portable (Original: `FileTypeRegistration.cs:33-36`).

use crate::adapters::Adapter;
use crate::model::{INTEGRATIONS, IntegrationId, IntegrationState, Os};
use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::Arc;

/// A machine policy for run-at-login: `Some(true)` forces it on, `Some(false)` off.
pub type StartupPolicy = Arc<dyn Fn() -> Option<bool> + Send + Sync>;
/// Whether the app is portable.
pub type PortableFlag = Arc<dyn Fn() -> bool + Send + Sync>;

/// One row of the Integration settings page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IntegrationStatus {
    /// The integration.
    pub id: IntegrationId,
    /// English label.
    pub label: &'static str,
    /// The live state.
    pub state: IntegrationState,
    /// The toggle shows "on".
    pub on: bool,
    /// The toggle can be changed.
    pub toggleable: bool,
}

/// The integrations of one OS.
pub struct IntegrationService {
    os: Os,
    adapters: BTreeMap<IntegrationId, Box<dyn Adapter>>,
    portable: PortableFlag,
    startup_policy: StartupPolicy,
}

impl IntegrationService {
    /// A service over the adapters of `os`; not portable, no policy.
    pub fn new(os: Os, adapters: BTreeMap<IntegrationId, Box<dyn Adapter>>) -> Self {
        Self {
            os,
            adapters,
            portable: Arc::new(|| false),
            startup_policy: Arc::new(|| None),
        }
    }

    /// Reads the portable flag from `portable` (a portable app does not re-register file types).
    pub fn with_portable(mut self, portable: PortableFlag) -> Self {
        self.portable = portable;
        self
    }

    /// Reads the run-at-login policy from `policy`.
    pub fn with_startup_policy(mut self, policy: StartupPolicy) -> Self {
        self.startup_policy = policy;
        self
    }

    /// The state of one integration.
    fn state_of(&self, id: IntegrationId) -> IntegrationState {
        // No adapter on this OS.
        let Some(adapter) = self.adapters.get(&id) else {
            return IntegrationState::Unsupported;
        };
        // A machine policy decides run-at-login and overrides whatever the OS reports.
        if id == IntegrationId::Startup {
            // Forced on, forced off, or no policy.
            match (self.startup_policy)() {
                Some(true) => return IntegrationState::EnabledByPolicy,
                Some(false) => return IntegrationState::DisabledByPolicy,
                None => {}
            }
        }
        // An adapter that fails to read reports the integration as off.
        adapter.check().unwrap_or(IntegrationState::Disabled)
    }

    /// The row of one integration.
    fn status_of(&self, id: IntegrationId) -> IntegrationStatus {
        let state = self.state_of(id);
        let label = INTEGRATIONS.iter().find(|i| i.id == id).map_or("", |i| i.label);
        IntegrationStatus {
            id,
            label,
            state,
            on: state.is_on(),
            toggleable: state.is_toggleable(),
        }
    }

    /// The integrations of this OS with their live states.
    pub fn list(&self) -> Vec<IntegrationStatus> {
        INTEGRATIONS
            .iter()
            .filter(|i| i.platforms.contains(&self.os))
            .map(|i| self.status_of(i.id))
            .collect()
    }

    /// Turns one on or off; the error is the text for the user.
    pub fn set(&self, id: IntegrationId, on: bool) -> Result<IntegrationStatus, String> {
        let status = self.status_of(id);
        // Locked or missing integrations cannot be toggled.
        if !status.toggleable {
            return Err(if status.state == IntegrationState::Unsupported {
                "This integration is not available on this system.".to_owned()
            } else {
                "This setting is controlled by a system policy.".to_owned()
            });
        }
        // The toggle is only offered when an adapter exists; a missing one reads as unavailable.
        let Some(adapter) = self.adapters.get(&id) else {
            return Err("This integration is not available on this system.".to_owned());
        };
        // The OS may refuse (permissions, read-only folders).
        if on {
            adapter.create()?
        } else {
            adapter.remove()?
        }
        Ok(self.status_of(id))
    }

    /// Start-up: missing file types are registered again (not in portable mode).
    pub fn register_missing_file_types(&self) {
        // A portable app leaves the system alone.
        if (self.portable)() {
            return;
        }
        // Both file types of ShareX.
        for id in [IntegrationId::FileTypeSxcu, IntegrationId::FileTypeSxie] {
            // Only types this OS has, and only when missing; a refusal is not fatal at start-up.
            if let Some(adapter) = self.adapters.get(&id)
                && self.state_of(id) == IntegrationState::Disabled
            {
                let _ = adapter.create();
            }
        }
    }
}
