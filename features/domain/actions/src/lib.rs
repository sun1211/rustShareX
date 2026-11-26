//! The `actions` feature: external programs run on a saved file (architect §5.5, plan R4-11).
//!
//! Original: `ExternalProgram`, `WorkerTask.PerformActions`, `TaskHelpers.AddDefaultExternalPrograms`. Ported from:
//! `$TS packages/core/src/services/actions-service.ts` and `apps/desktop/src/main/{default-actions,program-confirm}.ts`.
//! No UI here (the action editor is a later card). The tasks feature (R4-08) calls [`run::run_all`] from its own file
//! job; the commands serve the Actions page, the CLI and tests.

pub mod commands;
pub mod model;
pub mod rules;
pub mod run;
pub mod state;

pub use model::ExternalProgram;
pub use state::{ActionsDeps, ActionsEnv, ActionsState, Expand};

use std::path::PathBuf;
use std::sync::Arc;
use sx_contracts::os::Os;
use sx_kernel::{Feature, FeatureKind, InstallError, Installer};
use sx_platform::bundle::Platform;

/// The feature. Holds the platform pieces its jobs need (the kernel's job environment does not carry them yet).
pub struct Actions {
    deps: Arc<ActionsDeps>,
}

impl Actions {
    /// Actions on the platform's files and processes. `search_path` is the `PATH` the default-program lookup searches;
    /// the program path is used as written (no folder variables).
    pub fn new(platform: &Platform, os: Os, search_path: Vec<PathBuf>) -> Self {
        Self::with_expand(platform, os, search_path, Arc::new(|path: &str| path.to_owned()))
    }

    /// Like [`Actions::new`], with a folder-variable expansion for the program path.
    pub fn with_expand(platform: &Platform, os: Os, search_path: Vec<PathBuf>, expand: Expand) -> Self {
        Self {
            deps: Arc::new(ActionsDeps {
                fs: Arc::clone(&platform.fs),
                process: Arc::clone(&platform.process),
                expand,
                search_path,
                os,
            }),
        }
    }
}

impl Feature for Actions {
    fn id(&self) -> &'static str {
        "actions"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // The platform pieces first: commands read them from this slice.
        ins.slice(false, ActionsEnv(Arc::clone(&self.deps)))?;
        // The state the Actions page reads.
        ins.slice(true, ActionsState::default())?;
        commands::install(ins)
    }
}
