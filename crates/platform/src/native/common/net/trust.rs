//! Trust on first use for FTPS certificates and SFTP host keys (ADR 0017, X9).
//!
//! Original: `FTPSClient` accepted every certificate and `SftpClient` showed a fingerprint prompt (`HostKey`).
//! Ported from: `$TS packages/node/src/{ftp-client,sftp-client}.ts` and its trust store.
//!
//! The first connection to `host:port` records the fingerprint of what the server showed; every later connection
//! must show the same one. A different one is `Permission` before any password is sent. Fingerprints are public
//! data (not secrets), so the store is a plain JSON file.

use crate::error::{PlatformError, PlatformResult};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

/// Remembers the fingerprint each server showed first. Ids look like `ssh://host:22` and `ftps://host:21`.
pub trait TrustStore: Send + Sync {
    /// The fingerprint remembered for `id`.
    fn pinned(&self, id: &str) -> Option<String>;
    /// Remembers `fingerprint` for `id`, replacing an older one.
    fn pin(&self, id: &str, fingerprint: &str) -> PlatformResult<()>;
    /// Forgets `id` (the user accepted a new key); forgetting an unknown id is fine.
    fn forget(&self, id: &str) -> PlatformResult<()>;
}

/// Locks a mutex; a poisoned lock still holds a usable map.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A store that lives as long as the process (tests, and runs with no settings folder).
#[derive(Default)]
pub struct MemoryTrustStore {
    pins: Mutex<BTreeMap<String, String>>,
}

impl TrustStore for MemoryTrustStore {
    fn pinned(&self, id: &str) -> Option<String> {
        lock(&self.pins).get(id).cloned()
    }

    fn pin(&self, id: &str, fingerprint: &str) -> PlatformResult<()> {
        lock(&self.pins).insert(id.to_owned(), fingerprint.to_owned());
        Ok(())
    }

    fn forget(&self, id: &str) -> PlatformResult<()> {
        lock(&self.pins).remove(id);
        Ok(())
    }
}

/// A store kept in one JSON file (`{"ssh://host:22": "SHA256:..."}`), rewritten atomically on every change.
pub struct FileTrustStore {
    path: PathBuf,
    pins: Mutex<BTreeMap<String, String>>,
}

impl FileTrustStore {
    /// Opens the file; a missing one is an empty store, an unreadable or malformed one is an error (a damaged file
    /// must never silently turn every server back into a first use).
    pub fn open(path: impl Into<PathBuf>) -> PlatformResult<Self> {
        let path = path.into();
        // Read the pins, tolerating only a missing file
        let pins = match std::fs::read(&path) {
            // The file must be a flat string map
            Ok(bytes) => serde_json::from_slice::<BTreeMap<String, String>>(&bytes)
                .map_err(|_| PlatformError::Invalid("trust store file is not valid".into()))?,
            // First run: nothing is pinned yet
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => BTreeMap::new(),
            Err(e) => {
                // Any other read failure must not look like a first use
                return Err(PlatformError::Io(format!(
                    "cannot read the trust store: {}",
                    e.kind()
                )));
            }
        };
        Ok(Self {
            path,
            pins: Mutex::new(pins),
        })
    }

    /// Writes the map next to the file and renames it over the old one.
    fn save(&self, pins: &BTreeMap<String, String>) -> PlatformResult<()> {
        let json = serde_json::to_vec_pretty(pins)
            .map_err(|_| PlatformError::Invalid("trust store cannot be written".into()))?;
        let tmp = self.path.with_extension("json.tmp");
        // A missing settings folder is created on first write
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| PlatformError::Io(format!("cannot write the trust store: {}", e.kind())))?;
        }
        std::fs::write(&tmp, json)
            .and_then(|()| std::fs::rename(&tmp, &self.path))
            .map_err(|e| PlatformError::Io(format!("cannot write the trust store: {}", e.kind())))
    }
}

impl TrustStore for FileTrustStore {
    fn pinned(&self, id: &str) -> Option<String> {
        lock(&self.pins).get(id).cloned()
    }

    fn pin(&self, id: &str, fingerprint: &str) -> PlatformResult<()> {
        let mut pins = lock(&self.pins);
        // Written first so a failed write leaves memory and disk the same
        let mut next = pins.clone();
        next.insert(id.to_owned(), fingerprint.to_owned());
        self.save(&next)?;
        *pins = next;
        Ok(())
    }

    fn forget(&self, id: &str) -> PlatformResult<()> {
        let mut pins = lock(&self.pins);
        // Nothing to forget: no write
        if !pins.contains_key(id) {
            return Ok(());
        }
        let mut next = pins.clone();
        next.remove(id);
        self.save(&next)?;
        *pins = next;
        Ok(())
    }
}

/// The TOFU rule: first use pins `fingerprint`, a match passes, a different value is `Permission`.
pub(super) fn tofu(store: &dyn TrustStore, id: &str, fingerprint: &str) -> PlatformResult<()> {
    match store.pinned(id) {
        // Same key as the first time
        Some(known) if known == fingerprint => Ok(()),
        // A different key: a reinstall or a man in the middle; the user decides by forgetting the old pin
        Some(_) => Err(PlatformError::Permission(format!("host key of {id} changed"))),
        // First use: remember it
        None => store.pin(id, fingerprint),
    }
}
