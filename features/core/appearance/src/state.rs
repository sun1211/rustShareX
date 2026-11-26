//! State of the appearance feature.

use crate::rules::{Accent, DEFAULT_ACCENT, Theme, ThemeChoice, derive_accent};
use serde::{Serialize, Serializer};

/// The language choice that follows the OS.
pub const LANGUAGE_AUTOMATIC: &str = "Automatic";

/// What every window styles itself from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AppearanceState {
    /// The user's theme choice.
    pub theme_choice: ThemeChoice,
    /// The resolved theme.
    pub theme: Theme,
    /// The accent colour the user chose.
    pub accent_choice: String,
    /// The derived accent set.
    pub accent: Accent,
    /// The language choice: a tag or `Automatic`.
    pub language_choice: String,
    /// The language shown.
    pub language: String,
    /// `ltr` or `rtl`.
    pub direction: String,
    /// The OS prefers a dark appearance.
    pub os_prefers_dark: bool,
    /// The OS language tag.
    pub os_language: String,
    /// Bumped on every change so windows restyle.
    pub revision: u64,
}

impl Default for AppearanceState {
    fn default() -> Self {
        Self {
            theme_choice: ThemeChoice::System,
            // Light until the OS says otherwise, as `resolveTheme("system", false)`.
            theme: Theme::Light,
            accent_choice: DEFAULT_ACCENT.to_owned(),
            accent: derive_accent(DEFAULT_ACCENT),
            language_choice: LANGUAGE_AUTOMATIC.to_owned(),
            language: "en".to_owned(),
            direction: "ltr".to_owned(),
            os_prefers_dark: false,
            os_language: "en".to_owned(),
            revision: 0,
        }
    }
}

/// The languages the app has translations for. Never written.
#[derive(Clone)]
pub struct AppearanceEnv {
    /// Language tags, such as `en`, `de`, `ar`.
    pub languages: Vec<String>,
}

impl Serialize for AppearanceEnv {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Only how many languages exist.
        serializer.serialize_u64(self.languages.len() as u64)
    }
}
