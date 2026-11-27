//! The `update` feature: update check logic (plan R4-14, flow 01 §8, X15).
//!
//! Original: `GitHubUpdateManager`. Ported from: `$TS update-service.ts` and the desktop `updater.ts` logic. It checks the
//! GitHub Releases feed one minute after start-up and then hourly through the scheduler, asks the user, and hands the
//! installer to the platform `Updater` (download, digest check, apply on quit). The installer swap itself is R9-11.

pub mod commands;
pub mod feed;
pub mod model;
pub mod state;
pub mod version;

pub use model::{UpdateCheck, UpdateInfo, UpdateSource};
pub use state::{UpdateDeps, UpdateEnv, UpdateState};

use std::sync::Arc;
use sx_kernel::{Feature, FeatureKind, InstallError, Installer};
use sx_platform::bundle::Platform;

/// The platform name used in installer asset names (`ShareX-macos-arm64.pkg`).
fn asset_hint() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

/// The feature.
pub struct Update {
    env: UpdateEnv,
}

impl Update {
    /// The update manager over the ShareX release feed on the platform's HTTP client, for the running `version`.
    pub fn new(platform: &Platform, version: &str) -> Self {
        let source = feed::GithubFeed::new(
            Arc::clone(&platform.http),
            feed::DEFAULT_FEED_URL,
            version,
            &asset_hint(),
        );
        Self::with_source(platform, Arc::new(source))
    }

    /// The update manager over another feed (tests, mirrors).
    pub fn with_source(platform: &Platform, source: Arc<dyn UpdateSource>) -> Self {
        Self {
            env: UpdateEnv(Arc::new(UpdateDeps {
                source,
                updater: Arc::clone(&platform.updater),
                launcher: Arc::clone(&platform.launcher),
            })),
        }
    }
}

impl Feature for Update {
    fn id(&self) -> &'static str {
        "update"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // The platform pieces first: commands read them from this slice.
        ins.slice(false, self.env.clone())?;
        // The session flags and the open question.
        ins.slice(true, UpdateState::default())?;
        commands::install(ins)
    }
}
