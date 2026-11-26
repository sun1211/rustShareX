//! Persistence helpers: versioned reads with a migration chain, atomic writes as effects, debounced saves
//! (invariant I10, architect §13).
//!
//! Original: none (new architecture). Ported from: `$TS packages/core/src/persist/` (version marker, migration
//! chain, unknown fields kept). The file system itself is reached through [`AtomicWriter`] (R1-10 provides the
//! platform implementation); this module never touches `std::fs`.

use crate::command::{CommandRequest, Ctx};
use crate::effects::Effect;
use crate::scheduler::TimerKey;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// Name of the field that holds a structure's version.
pub const VERSION_FIELD: &str = "version";

/// One step of the migration chain: converts the JSON of version `n` into version `n + 1`.
pub type Migration = fn(Value) -> Result<Value, String>;

/// Why a versioned read failed.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum PersistError {
    /// The bytes are not JSON.
    #[error("not valid JSON: {0}")]
    Json(String),
    /// The top level is not an object, so it cannot carry a version.
    #[error("the document is not a JSON object")]
    NotObject,
    /// The file was written by a newer app; opening it could lose fields.
    #[error("version {found} is newer than the supported version {current}")]
    TooNew {
        /// The version in the file.
        found: u64,
        /// The newest version this build understands.
        current: u32,
    },
    /// The version field is not a non-negative whole number.
    #[error("the `version` field is not a whole number")]
    BadVersion,
    /// No migration is registered for a version on the way up.
    #[error("no migration from version {0}")]
    MissingMigration(u32),
    /// A migration refused the data.
    #[error("migration from version {from} failed: {detail}")]
    Migration {
        /// The version it started from.
        from: u32,
        /// Its message.
        detail: String,
    },
}

/// A successfully read document.
#[derive(Clone, Debug, PartialEq)]
pub struct Loaded {
    /// The document at the current version; fields no migration knew are kept as they were.
    pub value: Value,
    /// The version found in the file (0 when it had none).
    pub from: u32,
    /// True when at least one migration ran, so the caller should write the file back.
    pub migrated: bool,
}

/// Reads `bytes`, runs the migrations from the file's version up to `current` and stamps the version.
/// `migrations[n]` converts version `n` to `n + 1`. A missing version counts as 0.
pub fn read_versioned(bytes: &[u8], current: u32, migrations: &[Migration]) -> Result<Loaded, PersistError> {
    let mut value: Value = serde_json::from_slice(bytes).map_err(|e| PersistError::Json(e.to_string()))?;
    // No version field means a file from before versioning (0).
    let found = match value
        .as_object()
        .ok_or(PersistError::NotObject)?
        .get(VERSION_FIELD)
    {
        None => 0,
        Some(v) => v.as_u64().ok_or(PersistError::BadVersion)?,
    };
    // A newer file is refused rather than silently downgraded.
    if found > u64::from(current) {
        return Err(PersistError::TooNew { found, current });
    }
    let from = u32::try_from(found).map_err(|_| PersistError::BadVersion)?;
    // Apply each step in order; every one must exist.
    for version in from..current {
        let step = migrations
            .get(version as usize)
            .ok_or(PersistError::MissingMigration(version))?;
        value = step(value).map_err(|detail| PersistError::Migration {
            from: version,
            detail,
        })?;
    }
    // Stamp the current version so the next read needs no migration.
    if let Some(object) = value.as_object_mut() {
        object.insert(VERSION_FIELD.to_owned(), Value::from(current));
    }
    Ok(Loaded {
        value,
        from,
        migrated: from < current,
    })
}

/// Writes a file so that readers see the old or the new content, never a mix (temp file, flush, rename).
pub trait AtomicWriter: Send + Sync {
    /// Writes `bytes` to `path`. With `keep_backup` the previous content is kept as the `.bak` next to it.
    fn write_atomic(&self, path: &Path, bytes: &[u8], keep_backup: bool) -> Result<(), String>;
}

/// An in-memory [`AtomicWriter`] for tests; it can be told to fail.
#[derive(Clone, Default)]
pub struct MemWriter {
    files: Arc<Mutex<BTreeMap<PathBuf, Vec<u8>>>>,
    fail: Arc<AtomicBool>,
}

impl MemWriter {
    /// An empty file system.
    pub fn new() -> Self {
        Self::default()
    }

    /// Makes every later write fail (true) or succeed (false).
    pub fn set_failing(&self, failing: bool) {
        self.fail.store(failing, Ordering::SeqCst);
    }

    /// The content of `path`, if written.
    pub fn read(&self, path: &Path) -> Option<Vec<u8>> {
        self.files
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(path)
            .cloned()
    }
}

impl AtomicWriter for MemWriter {
    fn write_atomic(&self, path: &Path, bytes: &[u8], keep_backup: bool) -> Result<(), String> {
        // A failed write changes nothing, like a failed rename.
        if self.fail.load(Ordering::SeqCst) {
            return Err("disk full".to_owned());
        }
        let mut files = self.files.lock().unwrap_or_else(PoisonError::into_inner);
        // The backup is the content that was there before this write.
        if keep_backup && let Some(old) = files.get(path).cloned() {
            let mut name = path.as_os_str().to_owned();
            name.push(".bak");
            files.insert(PathBuf::from(name), old);
        }
        files.insert(path.to_path_buf(), bytes.to_vec());
        Ok(())
    }
}

/// An effect that writes `bytes` to `path` atomically. `done` is posted when it succeeded, `failed` when the
/// write returned an error; a panic posts `failed` too, so a lost save is always a command (never silent).
pub fn write_effect(
    writer: Arc<dyn AtomicWriter>,
    path: PathBuf,
    bytes: Vec<u8>,
    keep_backup: bool,
    done: Option<CommandRequest>,
    failed: Option<CommandRequest>,
) -> Effect {
    let on_error = failed.clone();
    Effect {
        name: "PersistWrite",
        run: Box::new(
            move |_env| match writer.write_atomic(&path, &bytes, keep_backup) {
                Ok(()) => done,
                Err(_) => on_error,
            },
        ),
        failure: failed,
    }
}

/// Requests `then` after `delay`; asking again with the same key before it fires restarts the wait, so a burst
/// of changes saves once, `delay` after the last one.
pub fn debounce(ctx: &mut Ctx, key: &str, delay: Duration, then: CommandRequest) {
    ctx.schedule(TimerKey(format!("debounce:{key}")), delay, then);
}

/// Writes through the platform file system, so a save is atomic on every OS and never calls `std::fs` here.
pub struct FsWriter(pub Arc<dyn sx_platform::fs::FileSystem>);

impl AtomicWriter for FsWriter {
    fn write_atomic(&self, path: &Path, bytes: &[u8], keep_backup: bool) -> Result<(), String> {
        self.0
            .write_atomic(path, bytes, keep_backup)
            .map_err(|e| e.to_string())
    }
}
