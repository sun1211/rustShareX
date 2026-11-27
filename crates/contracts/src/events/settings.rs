//! Settings events.

use super::Event;

/// A settings section changed (for example `capture`, `upload`, `hotkeys`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsChanged {
    /// Section name.
    pub section: String,
}

impl Event for SettingsChanged {}

/// The upload feature edited the uploaders document; the settings feature takes the draft over and saves it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UploadersEdited {
    /// Revision of the `UploadersDraft` that holds the edit.
    pub revision: u64,
}

impl Event for UploadersEdited {}
