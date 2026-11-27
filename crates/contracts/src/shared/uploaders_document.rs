//! The uploaders settings document as text, handed between the `settings` and `upload` features (architect §6: a slice
//! has one writer, so each direction has its own slice).
//!
//! The text holds tokens and passwords: both slices serialise only the revision, so `state.inspect` never shows them.

use serde::{Serialize, Serializer};

/// The document the settings feature holds (written by settings only; upload reads it before each command).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UploadersDocument {
    /// `UploadersConfig` as ShareX JSON; empty before the first load.
    pub text: String,
    /// Grows with every change of `text`.
    pub revision: u64,
}

/// The document the upload feature edited (written by upload only; settings takes it over on `UploadersEdited`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UploadersDraft {
    /// `UploadersConfig` as ShareX JSON.
    pub text: String,
    /// Grows with every edit.
    pub revision: u64,
}

/// What a slice shows: the revision only, never the text.
#[derive(Serialize)]
struct Shown {
    /// The revision.
    revision: u64,
}

impl Serialize for UploadersDocument {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        Shown {
            revision: self.revision,
        }
        .serialize(s)
    }
}

impl Serialize for UploadersDraft {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        Shown {
            revision: self.revision,
        }
        .serialize(s)
    }
}
