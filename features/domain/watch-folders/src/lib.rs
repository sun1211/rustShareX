//! The `watch_folders` feature: workflows may watch folders; a new file that is ready is optionally moved into the
//! screenshots folder and uploaded with that workflow's settings (flow 13, plan R7-15).
//!
//! Original: `WatchFolderManager`, `WatchFolder`. Ported from: `$TS packages/core/src/services/watch-folder-service.ts`.
//! No UI here: the folder list is edited in the task settings window (workflows feature), which tells this feature
//! about its owners with `watch_folders.sync`. The OS sink only posts to the inbox ([`WatchInbox`]).

pub mod commands;
pub mod model;
pub mod rules;
pub mod state;

pub use model::{Folder, Owner, OwnerRef};
pub use state::{Sleeper, ThreadSleeper, WatchDeps, WatchEnv, WatchInbox, WatchState};

use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use sx_kernel::scheduler::Clock;
use sx_kernel::{Feature, FeatureKind, InstallError, Installer};
use sx_platform::bundle::Platform;

/// The feature.
pub struct WatchFolders {
    deps: Arc<WatchDeps>,
}

impl WatchFolders {
    /// Watch folders on the platform's watcher and file system, with the real clock supplied by the caller.
    pub fn new(platform: &Platform, clock: Arc<dyn Clock>) -> Self {
        Self::with_sleeper(platform, clock, Arc::new(ThreadSleeper))
    }

    /// Like [`WatchFolders::new`] with another way to wait (tests).
    pub fn with_sleeper(platform: &Platform, clock: Arc<dyn Clock>, sleeper: Arc<dyn Sleeper>) -> Self {
        Self {
            deps: Arc::new(WatchDeps {
                fs: Arc::clone(&platform.fs),
                watcher: Arc::clone(&platform.watcher),
                documents: platform.paths.documents(),
                clock,
                sleeper,
                inbox: Arc::default(),
                handles: std::sync::Mutex::default(),
                generation: AtomicU64::new(0),
            }),
        }
    }

    /// Where the composition root connects the runtime's inbox after the kernel starts.
    pub fn inbox(&self) -> Arc<WatchInbox> {
        Arc::clone(&self.deps.inbox)
    }
}

impl Feature for WatchFolders {
    fn id(&self) -> &'static str {
        "watch_folders"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // The platform pieces first: commands read them from this slice.
        ins.slice(false, WatchEnv(Arc::clone(&self.deps)))?;
        // What is registered, for the settings page and tests.
        ins.slice(true, WatchState::default())?;
        commands::install(ins)
    }
}
