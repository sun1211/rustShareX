//! The `permissions` core feature: the macOS permission checklist, the onboarding decision and the OS pages
//! (architect §5.5, plan R4-03).
//!
//! Original: none (macOS TCC is new). Ported from: `$TS packages/core/src/services/permission-service.ts`. No window
//! here: the onboarding window (R5-15) reads `PermissionsState`.

pub mod commands;
pub mod rules;
pub mod state;
#[cfg(feature = "ui")]
pub mod ui;

/// The English catalog of the feature (commands, the checklist and the onboarding window).
pub const PERMISSIONS_EN: &str = include_str!("../i18n/en.ftl");

pub use state::{FfmpegLookup, PermissionsEnv, PermissionsState};

use std::sync::Arc;
use sx_kernel::{Feature, FeatureKind, InstallError, Installer};
use sx_platform::bundle::Platform;

/// The feature. Holds the OS handles its effects use.
pub struct Permissions {
    env: PermissionsEnv,
}

impl Permissions {
    /// Permissions over the platform's inspector and launcher.
    pub fn new(platform: &Platform) -> Self {
        Self {
            env: PermissionsEnv {
                inspector: Arc::clone(&platform.permissions),
                launcher: Arc::clone(&platform.launcher),
                ffmpeg: None,
            },
        }
    }

    /// The same feature with an FFmpeg lookup: the checklist gets its FFmpeg row, read again at every refresh.
    #[must_use]
    pub fn with_ffmpeg(mut self, lookup: FfmpegLookup) -> Self {
        self.env.ffmpeg = Some(lookup);
        self
    }
}

impl Feature for Permissions {
    fn id(&self) -> &'static str {
        "permissions"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Core
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // The OS handles first: effects read them from this slice.
        ins.slice(false, self.env.clone())?;
        // The checklist the onboarding window reads.
        ins.slice(true, PermissionsState::default())?;
        commands::install(ins)
    }
}
