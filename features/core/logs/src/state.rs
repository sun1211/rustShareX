//! State of the logs feature.

use serde::{Serialize, Serializer};
use std::path::PathBuf;
use std::sync::Arc;
use sx_platform::fs::FileSystem;

/// Lines kept for the debug window unless configured otherwise.
pub const DEFAULT_CAPACITY: usize = 1000;
/// Most lines the window may keep.
pub const MAX_CAPACITY: usize = 10_000;
/// Rotate when the file reaches this size (1 MiB).
pub const DEFAULT_MAX_BYTES: u64 = 1_048_576;
/// Rotated files kept: `log.1` … `log.N`.
pub const DEFAULT_KEEP: u32 = 3;

/// The log file sink's settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileSink {
    /// Lines are also written to the file.
    pub enabled: bool,
    /// The live file.
    pub path: PathBuf,
    /// Rotate when the file reaches this size.
    pub max_bytes: u64,
    /// How many rotated files are kept.
    pub keep: u32,
}

/// The ring buffer and the file queue. Lines hold redacted text but may still describe user activity, so the lines
/// and the file path are `serde(skip)`: `state.inspect` shows sizes only.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LogsState {
    /// The last lines, oldest first.
    #[serde(skip)]
    pub lines: Vec<String>,
    /// How many lines are kept.
    pub count: usize,
    /// Most lines kept.
    pub capacity: usize,
    /// `DisableLogging` policy or setting: nothing is recorded.
    pub disabled: bool,
    /// Bumped per line so the window can stream.
    pub revision: u64,
    /// File sink settings.
    #[serde(skip)]
    pub file: FileSink,
    /// The file sink is on.
    pub file_enabled: bool,
    /// JSON lines waiting for the file.
    #[serde(skip)]
    pub pending: Vec<String>,
    /// Lines written to the file so far.
    pub written: u64,
}

impl Default for LogsState {
    fn default() -> Self {
        Self {
            lines: Vec::new(),
            count: 0,
            capacity: DEFAULT_CAPACITY,
            disabled: false,
            revision: 0,
            file: FileSink {
                enabled: false,
                path: PathBuf::new(),
                max_bytes: DEFAULT_MAX_BYTES,
                keep: DEFAULT_KEEP,
            },
            file_enabled: false,
            pending: Vec::new(),
            written: 0,
        }
    }
}

/// The file system, reachable from commands through a slice. Never written.
#[derive(Clone)]
pub struct LogsEnv(pub Arc<dyn FileSystem>);

impl Serialize for LogsEnv {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Nothing worth inspecting.
        serializer.serialize_unit()
    }
}
