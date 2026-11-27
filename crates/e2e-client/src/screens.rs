//! Helpers every screen suite shares (`$TS` `support/screens.ts`): a screen's root id and its controls by id.

use serde_json::Value;

/// The accessibility id of a screen root: `S-SHELL-01` is `s-shell-01`.
pub fn screen_root(screen_id: &str) -> String {
    screen_id.to_lowercase()
}

/// Every accessibility id in an inspect reply, in tree order (the screen's control inventory).
pub fn test_ids_in(inspect: &Value) -> Vec<String> {
    inspect["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|node| node["id"].as_str())
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The light or dark theme of a visual comparison.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    /// Light theme.
    Light,
    /// Dark theme.
    Dark,
}

impl Theme {
    /// The name used in baseline file names.
    pub fn name(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
}
