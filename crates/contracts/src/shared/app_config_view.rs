//! The slice of app settings other features read.

use serde::{Deserialize, Serialize};

/// App-wide settings every feature may read.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppConfigView {
    /// UI language tag (empty = automatic).
    pub language: String,
    /// Screenshots folder.
    pub screenshots_folder: String,
    /// True when the tray icon shows.
    pub show_tray: bool,
}
