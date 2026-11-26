//! The `recent` core feature: the recent-tasks list of the tray menu (architect §5.5, plan R4-03).
//!
//! Original: `RecentTaskManager`, flow 16 §4. Ported from: `$TS services/recent-tasks-service.ts`. The list itself is
//! never serialised into `state.inspect` (URLs and paths are user content, convention §13); only its size is.

pub mod commands;
pub mod state;

pub use state::{RecentEnv, RecentState, RecentTask, clamp_recent_count};

use std::sync::Arc;
use sx_kernel::{Feature, FeatureKind, InstallError, Installer};
use sx_platform::bundle::Platform;

/// The feature. Holds the launcher and clipboard its effects use (the effect environment does not carry them yet).
pub struct Recent {
    env: RecentEnv,
}

impl Recent {
    /// Recent tasks on the platform's launcher and clipboard.
    pub fn new(platform: &Platform) -> Self {
        Self {
            env: RecentEnv {
                launcher: Arc::clone(&platform.launcher),
                clipboard: Arc::clone(&platform.clipboard),
            },
        }
    }
}

impl Feature for Recent {
    fn id(&self) -> &'static str {
        "recent"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Core
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // The platform pieces first: commands read them from this slice.
        ins.slice(false, self.env.clone())?;
        // The list the tray menu reads.
        ins.slice(true, RecentState::default())?;
        commands::install(ins)
    }
}
