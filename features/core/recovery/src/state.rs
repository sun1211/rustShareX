//! Slices of the recovery feature. File names are user content, so the list is skipped when the state is
//! inspected (convention §13); the inspect view shows counters only.

use serde::{Deserialize, Serialize, Serializer};
use std::path::PathBuf;
use std::sync::Arc;
use sx_platform::fs::FileSystem;

/// The platform pieces the recovery jobs use. Jobs do not receive the platform bundle yet, so the composition root
/// hands the pieces over when it builds the feature.
pub struct RecoveryDeps {
    /// Files: list, stat, delete.
    pub fs: Arc<dyn FileSystem>,
    /// `<personal>/Recovery`; `None` in sandbox mode (no personal folder).
    pub folder: Option<PathBuf>,
    /// Where the recordings are; the unfinished ones of the Studio are found by their session files.
    pub recordings: PathBuf,
}

/// Holds [`RecoveryDeps`] in a slice so a command can reach them (`Command::run` has no `self`). Never written.
#[derive(Clone)]
pub struct RecoveryEnv(pub Arc<RecoveryDeps>);

impl Serialize for RecoveryEnv {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Only "is there a recovery folder" is worth showing.
        serializer.serialize_bool(self.0.folder.is_some())
    }
}

/// One file of the recovery folder.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecoveryFile {
    /// File name (one path component).
    pub name: String,
    /// Size in bytes.
    pub size: u64,
    /// Last modification, ms since the epoch.
    pub modified_ms: u64,
}

/// What the start-up dialog shows and what the feature last did.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryState {
    /// Scans started; an answer of an older scan is ignored.
    pub generation: u64,
    /// A scan is running.
    pub scanning: bool,
    /// Files offered for restore or discard.
    pub available: usize,
    /// Key of the last outcome of a removal (`deleted`, `kept_no_copy`…).
    pub last_outcome: Option<String>,
    /// Translation key of the last failure, cleared by the next success.
    pub last_error: Option<String>,
    /// Overlay pages recovered after a renderer crash.
    pub overlay_recoveries: u64,
    /// Other windows reloaded after a renderer ended.
    pub reloads: u64,
    /// Every renderer end seen, clean or not.
    pub renderer_ends: u64,
    /// Unhandled failures written to the log.
    pub failures_logged: u64,
    /// The files offered, by name.
    #[serde(skip)]
    pub files: Vec<RecoveryFile>,
    /// The session files of Studio recordings that were not finished, by path.
    #[serde(skip)]
    pub sessions: Vec<String>,
}
