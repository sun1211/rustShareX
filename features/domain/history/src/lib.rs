//! The `history` feature: the upload history in the database (architect §5.5, plan R4-09).
//!
//! Original: `ShareX.HistoryLib` (`HistoryManagerSQLite`, `HistoryForm` rules). Ported from: `$TS packages/core/src/
//! features/history/` (service, migration, statistics, completion, actions). No UI here; the window is a later card.

pub mod commands;
pub mod import;
pub mod jobs;
pub mod legacy;
pub mod model;
pub mod rules;
pub mod state;
pub mod stats;

pub use state::{HistoryDeps, HistoryEnv, HistoryState};

use std::sync::Arc;
use sx_kernel::{Feature, FeatureKind, InstallError, Installer};
use sx_platform::bundle::Platform;

/// The feature. Holds the platform pieces its jobs need (the kernel's job environment does not carry them yet).
pub struct History {
    deps: Arc<HistoryDeps>,
}

impl History {
    /// History on the platform's database.
    pub fn new(platform: &Platform) -> Self {
        Self {
            deps: Arc::new(HistoryDeps {
                db: Some(Arc::clone(&platform.history)),
                fs: Arc::clone(&platform.fs),
                http: Arc::clone(&platform.http),
            }),
        }
    }

    /// Sandbox mode: no personal folder, so history is off (every command but `history.record` is disabled).
    pub fn sandboxed(platform: &Platform) -> Self {
        Self {
            deps: Arc::new(HistoryDeps {
                db: None,
                fs: Arc::clone(&platform.fs),
                http: Arc::clone(&platform.http),
            }),
        }
    }
}

impl Feature for History {
    fn id(&self) -> &'static str {
        "history"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // The platform pieces first: commands read them from this slice.
        ins.slice(false, HistoryEnv(Arc::clone(&self.deps)))?;
        // The state windows and the control channel read.
        ins.slice(true, HistoryState::default())?;
        commands::install(ins)
    }
}
