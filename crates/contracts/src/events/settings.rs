//! Settings events.

use super::Event;

/// A settings section changed (for example `capture`, `upload`, `hotkeys`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsChanged {
    /// Section name.
    pub section: String,
}

impl Event for SettingsChanged {}
