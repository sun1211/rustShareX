//! `Updater`: download and stage an installer, apply it when the app quits (architect §7.11).

use crate::error::PlatformResult;
use std::path::PathBuf;

/// A downloaded update waiting for the next quit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StagedUpdate {
    /// The version it installs.
    pub version: String,
    /// The staged file.
    pub path: PathBuf,
}

/// Stages and applies updates.
pub trait Updater: Send + Sync {
    /// Downloads `url` and checks `sha256` (hex); a mismatch is `Invalid` and nothing stays staged.
    fn stage(&self, version: &str, url: &str, sha256: &str) -> PlatformResult<StagedUpdate>;
    /// The staged update, if any.
    fn pending(&self) -> PlatformResult<Option<StagedUpdate>>;
    /// Marks the staged update to be applied when the app quits.
    fn apply_on_quit(&self) -> PlatformResult<()>;
}
