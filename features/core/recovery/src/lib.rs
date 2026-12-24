//! The `recovery` feature: the recovery folder and crash recovery (architect §5.5, plan R4-10).
//!
//! Original: none (rebuild deviation X2, persist-before-risk). Ported from: `$TS apps/desktop/src/main/
//! crash-recovery.ts` and the recovery step of `image-task-service.ts`. No UI here; the start-up offer is a later card.
//! The write into the recovery folder belongs to the tasks feature (R4-07); this feature lists, restores, discards
//! and cleans up what is there.

pub mod commands;
pub mod jobs;
pub mod rules;
pub mod state;

pub use state::{RecoveryDeps, RecoveryEnv, RecoveryFile, RecoveryState};
use std::path::PathBuf;
use std::sync::Arc;
use sx_kernel::{Feature, FeatureKind, InstallError, Installer};
use sx_platform::bundle::Platform;

/// The strings of the feature (Fluent).
pub const RECOVERY_EN: &str = include_str!("../i18n/en.ftl");

/// The feature. Holds the platform pieces its jobs need (the kernel's job environment does not carry them yet).
pub struct Recovery {
    deps: Arc<RecoveryDeps>,
}

/// The folder the recorder writes to.
fn recordings(platform: &Platform) -> PathBuf {
    platform.paths.documents().join("ShareX").join("Screenshots")
}

impl Recovery {
    /// Recovery on the platform's file system and the folder `<personal>/Recovery`.
    pub fn new(platform: &Platform, folder: impl Into<PathBuf>) -> Self {
        Self {
            deps: Arc::new(RecoveryDeps {
                fs: Arc::clone(&platform.fs),
                folder: Some(folder.into()),
                recordings: recordings(platform),
            }),
        }
    }

    /// Sandbox mode: no personal folder, so no recovery folder (the folder commands are disabled).
    pub fn sandboxed(platform: &Platform) -> Self {
        Self {
            deps: Arc::new(RecoveryDeps {
                fs: Arc::clone(&platform.fs),
                folder: None,
                recordings: recordings(platform),
            }),
        }
    }
}

impl Feature for Recovery {
    fn id(&self) -> &'static str {
        "recovery"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Core
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // The platform pieces first: commands read them from this slice.
        ins.slice(false, RecoveryEnv(Arc::clone(&self.deps)))?;
        // The state the start-up offer reads.
        ins.slice(true, RecoveryState::default())?;
        commands::install(ins)
    }
}
