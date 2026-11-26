//! Fixture loader: resolves paths below the repo `fixtures/` folder and caches the bytes (R1-09).
//!
//! Original: none. Ported from: `$TS packages/core/src/testing/` fixture loading.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// Why a fixture could not be loaded.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum FixtureError {
    /// The relative path is absolute or climbs out of `fixtures/`.
    #[error("fixture path escapes the fixtures folder: {0}")]
    Escapes(String),
    /// The file does not exist or cannot be read.
    #[error("fixture not found: {0}")]
    Missing(PathBuf),
    /// The file is not valid UTF-8 (text loads only).
    #[error("fixture is not UTF-8: {0}")]
    NotUtf8(PathBuf),
}

/// The repository `fixtures/` folder, found from this crate's own location.
pub fn fixtures_dir() -> PathBuf {
    // crates/test-support -> crates -> repo root.
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

/// Resolves `relative` below `fixtures/`; absolute paths and `..` are refused.
pub fn fixture_path(relative: &str) -> Result<PathBuf, FixtureError> {
    let rel = Path::new(relative);
    // Only plain names may appear: no root, drive prefix, `..` or `.`.
    let plain = rel.components().all(|c| matches!(c, Component::Normal(_)));
    // Anything else would resolve outside the fixtures folder.
    if !plain {
        // Refuse it by name.
        return Err(FixtureError::Escapes(relative.to_owned()));
    }
    Ok(fixtures_dir().join(rel))
}

fn cache() -> &'static Mutex<HashMap<PathBuf, Arc<[u8]>>> {
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, Arc<[u8]>>>> = OnceLock::new();
    CACHE.get_or_init(Mutex::default)
}

/// The bytes of a fixture; each file is read once per process and shared afterwards.
pub fn fixture_bytes(relative: &str) -> Result<Arc<[u8]>, FixtureError> {
    let path = fixture_path(relative)?;
    // A poisoned cache only means another test panicked; the map is still valid.
    let mut cache = cache().lock().unwrap_or_else(PoisonError::into_inner);
    // Cache hit: hand out the shared allocation.
    if let Some(hit) = cache.get(&path) {
        return Ok(Arc::clone(hit));
    }
    let bytes: Arc<[u8]> = std::fs::read(&path)
        .map_err(|_| FixtureError::Missing(path.clone()))?
        .into();
    cache.insert(path, Arc::clone(&bytes));
    Ok(bytes)
}

/// A fixture as UTF-8 text.
pub fn fixture_text(relative: &str) -> Result<String, FixtureError> {
    let bytes = fixture_bytes(relative)?;
    // Decode a copy so the cached bytes stay shared.
    String::from_utf8(bytes.to_vec()).map_err(|_| FixtureError::NotUtf8(fixtures_dir().join(relative)))
}
