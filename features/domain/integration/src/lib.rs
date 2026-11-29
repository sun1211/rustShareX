//! The `integration` feature: OS integrations (plan R9-09, flow 18).
//!
//! Original: `IntegrationHelpers`, `StartupManager`, `FileTypeRegistration`. Ported from: `$TS os-integration.ts`,
//! `integration-service.ts` and `login-item.ts`. The registry keys, Linux files, native messaging manifests and the
//! per-OS adapter sets are logic here; `reg.exe`, the login item and the shortcut writer come in through seams.

pub mod adapters;
pub mod commands;
pub mod installer;
pub mod linux_files;
pub mod login_item;
pub mod macos;
pub mod model;
pub mod os;
pub mod registry;
pub mod service;

pub use adapters::{
    Adapter, FilesAdapter, LoginItem, LoginItemAdapter, ProcessRegistry, RegistryAdapter, RegistryRunner,
    ShortcutAdapter, ShortcutWriter, combine,
};
pub use linux_files::{autostart_desktop, import_handler_desktop, mime_xml};
pub use model::{IntegrationId, IntegrationState, Os};
pub use os::{OsEnv, create_os_adapters};
pub use registry::{
    RegKey, RegValue, reg_add_args, reg_delete_args, reg_query_args, root_keys, windows_keys,
};
pub use service::{IntegrationService, IntegrationStatus};

use serde::{Serialize, Serializer};
use std::sync::Arc;
use sx_kernel::{Feature, FeatureKind, InstallError, Installer};

/// Holds the service so commands can reach it through a never-written slice.
#[derive(Clone)]
pub struct IntegrationEnv(pub Arc<IntegrationService>);

impl Serialize for IntegrationEnv {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Nothing worth inspecting.
        serializer.serialize_unit()
    }
}

/// The detail of a failure with user paths and secrets removed.
pub(crate) fn redact_detail(detail: &str) -> String {
    sx_kernel::redact::redact(detail)
}

/// The feature.
pub struct Integration {
    env: IntegrationEnv,
}

impl Integration {
    /// The feature over a service built for the running OS.
    pub fn new(service: IntegrationService) -> Self {
        Self {
            env: IntegrationEnv(Arc::new(service)),
        }
    }
}

impl Feature for Integration {
    fn id(&self) -> &'static str {
        "integration"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // The service first: commands read it from this slice.
        ins.slice(false, self.env.clone())?;
        commands::install(ins)
    }
}
