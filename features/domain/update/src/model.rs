//! The shapes the update manager passes around.

use serde::{Deserialize, Serialize};

/// An update the feed offers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    /// The running version.
    pub current_version: String,
    /// The offered version.
    pub latest_version: String,
    /// The offer is a pre-release.
    pub is_pre_release: bool,
    /// The release page: opened by portable builds and used as the changelog link.
    pub release_url: String,
    /// The installer of this platform; `None` when the release has none.
    #[serde(default)]
    pub download_url: Option<String>,
    /// Hex SHA-256 of the installer; without it the update is never installed.
    #[serde(default)]
    pub sha256: Option<String>,
}

/// The answer of one feed request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum UpdateCheck {
    /// A newer version exists.
    UpdateAvailable(UpdateInfo),
    /// Nothing newer.
    UpToDate,
    /// The feed could not be read; the text is safe to show.
    Failed(String),
}

/// Asks a release feed (the network sits behind it).
pub trait UpdateSource: Send + Sync {
    /// Checks `channel` (`Release`, `PreRelease` or `Dev`); blocking, so it runs inside a job.
    fn check(&self, channel: &str) -> UpdateCheck;
}
