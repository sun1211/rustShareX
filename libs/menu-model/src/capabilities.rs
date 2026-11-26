//! The platform's capability table and the "which feature is missing for this job" rule.
//!
//! Ported from: `$TS features/jobs/requirements.ts` (`missingFeature`), `interfaces/capabilities.ts` (`isSupported`).

use std::collections::HashMap;
use sx_contracts::capabilities::{PlatformFeature, SupportLevel};
use sx_contracts::jobs::JobKind;

/// The desktop the menus are built for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Platform {
    /// Windows.
    Windows,
    /// macOS.
    Macos,
    /// Linux.
    Linux,
}

/// Support level per feature; a feature that is not listed is not supported.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Capabilities {
    levels: HashMap<PlatformFeature, SupportLevel>,
}

impl Capabilities {
    /// A table from (feature, level) pairs; a later pair for the same feature wins.
    pub fn from_pairs(pairs: &[(PlatformFeature, SupportLevel)]) -> Self {
        Self {
            levels: pairs.iter().copied().collect(),
        }
    }

    /// Whether the feature works at all (full or partial).
    pub fn is_supported(&self, feature: PlatformFeature) -> bool {
        // An unlisted feature is `None`
        self.levels.get(&feature).copied().unwrap_or(SupportLevel::None) != SupportLevel::None
    }
}

/// The first unmet feature of a job, or `None` when it can run here.
pub fn missing_feature(job: JobKind, capabilities: &Capabilities) -> Option<PlatformFeature> {
    // The catalog row lists every feature the job needs, in report order
    job.row()
        .requires
        .iter()
        .copied()
        .find(|feature| !capabilities.is_supported(*feature))
}
