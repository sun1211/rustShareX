//! The `update` feature: update check logic (plan R4-14, flow 01 §8, X15).
//!
//! Original: `GitHubUpdateManager`. Ported from: `$TS update-service.ts` and the desktop `updater.ts` logic. It checks the
//! GitHub Releases feed one minute after start-up and then hourly through the scheduler, asks the user, and hands the
//! installer to the platform `Updater` (download, digest check, apply on quit). The installer swap itself is R9-11.
//! The update-available window (S-COM-08) is in [`ui`], behind the `ui` feature.

pub mod commands;
pub mod feed;
pub mod model;
pub mod state;
#[cfg(feature = "ui")]
pub mod ui;
pub mod version;

pub use model::{UpdateCheck, UpdateInfo, UpdateSource};
pub use state::{UpdateDeps, UpdateEnv, UpdateState};

use std::sync::Arc;
use sx_kernel::{Feature, FeatureKind, InstallError, Installer};
use sx_platform::bundle::Platform;

/// English strings of the update window and the command names.
pub const UPDATE_EN: &str = include_str!("../i18n/en.ftl");

/// The platform name used in installer asset names (`ShareX-macos-arm64.pkg`).
fn asset_hint() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

/// The feature.
pub struct Update {
    env: UpdateEnv,
}

impl Update {
    /// The update manager over the release feed of `SHAREX_UPDATE_REPOSITORY` on the platform's HTTP client, for the
    /// running `version`. A build with no valid repository has no feed: its checks fail and ask nobody (deviation X12).
    pub fn new(platform: &Platform, version: &str) -> Self {
        // The process environment is the caller's environment here (the CLI)
        Self::with_repository(
            platform,
            version,
            std::env::var(feed::REPOSITORY_VAR).ok().as_deref(),
        )
    }

    /// [`Update::new`] with the value of `SHAREX_UPDATE_REPOSITORY` the caller read from its own environment (the desktop
    /// app reads it through the lookup it composes with, so a test never changes the process environment).
    pub fn with_repository(platform: &Platform, version: &str, repository: Option<&str>) -> Self {
        let repository = feed::update_repository(repository);
        // Only a configured repository gets a feed over the network
        let source: Arc<dyn UpdateSource> = match repository {
            Some(repository) => Arc::new(feed::GithubFeed::new(
                Arc::clone(&platform.http),
                &feed::feed_url(&repository),
                version,
                &asset_hint(),
            )),
            None => Arc::new(feed::NoFeed),
        };
        Self::with_source(platform, source)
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
