//! The remote storage browser's logic (S-DEST-07, F-T-31).
//!
//! Original: `RemoteStorageBrowserViewModel`. Ported from: `$TS packages/core/src/features/remote-storage` and
//! `services/remote-storage-service.ts`. The model is pure; the service runs each operation on its own session.

pub mod commands;
pub mod model;
pub mod providers;
pub mod service;
pub mod state;
#[cfg(feature = "ui")]
pub mod ui;

pub use model::{BrowserColumn, RemoteItem, Summary};
pub use service::{FAILED, ProviderInfo, RemoteBackend, RemoteSession, RemoteStorageService, SharedBackend};
pub use state::{RemoteEnv, RemoteState};

use std::sync::Arc;
use sx_kernel::{Feature, FeatureKind, InstallError, Installer};
use sx_platform::fs::FileSystem;
use sx_platform::launcher::Launcher;

/// The English catalog; the host adds it to the translator under the feature name `remote_storage`.
pub const REMOTE_STORAGE_EN: &str = include_str!("../i18n/en.ftl");

/// The feature: the browser's state and commands over a backend.
pub struct RemoteStorage {
    env: Arc<state::RemoteDeps>,
}

impl RemoteStorage {
    /// A browser over `backend`; `fs` reads the files to upload and writes the downloads; `launcher` opens addresses.
    pub fn new(backend: SharedBackend, fs: Arc<dyn FileSystem>, launcher: Arc<dyn Launcher>) -> Self {
        Self {
            env: Arc::new(state::RemoteDeps {
                service: RemoteStorageService::new(backend),
                fs,
                launcher,
            }),
        }
    }
}

impl Feature for RemoteStorage {
    fn id(&self) -> &'static str {
        "remote_storage"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // The service first: commands read it from this slice
        ins.slice(false, RemoteEnv(Arc::clone(&self.env)))?;
        ins.slice(true, RemoteState::default())?;
        commands::install(ins)
    }
}
