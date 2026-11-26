//! The `appearance` core feature: theme (system / light / dark), accent colour and language with live switching
//! (architect §5.5, plan R4-03, deviation X11).
//!
//! Original: `ThemeManager.ApplyAccentColor`, `ApplicationThemeOptions`. Ported from: `$TS packages/tokens/src/accent.ts`,
//! `packages/ui-dom/src/theme/theme.tsx`, `apps/desktop/e2e/settings-appearance.test.ts`. No window here: every window
//! reads `AppearanceState` and sets its own attributes.

pub mod commands;
pub mod rules;
pub mod state;

pub use state::{AppearanceEnv, AppearanceState};

use sx_kernel::{Feature, FeatureKind, InstallError, Installer};

/// The feature. Knows which languages have translations.
pub struct Appearance {
    languages: Vec<String>,
}

impl Appearance {
    /// Appearance over the available language tags (`en` is the fallback when no tag matches the OS).
    pub fn new(languages: &[&str]) -> Self {
        Self {
            languages: languages.iter().map(|l| (*l).to_owned()).collect(),
        }
    }
}

impl Feature for Appearance {
    fn id(&self) -> &'static str {
        "appearance"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Core
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // The language list first: commands read it from this slice.
        ins.slice(
            false,
            AppearanceEnv {
                languages: self.languages.clone(),
            },
        )?;
        // The state every window styles itself from.
        ins.slice(true, AppearanceState::default())?;
        commands::install(ins)
    }
}
