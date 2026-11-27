//! `FileSystem` on the real disk: atomic replace, backup, exclusive create, directory listing.
//!
//! Original: `FileHelpers` in `ShareX.HelpersLib` (`CreateDirectoryFromFilePath`, copy/move/delete helpers).
//! Ported from: `$TS packages/node/src/node-file-system.ts`. A write goes to a temporary sibling first and is moved over
//! the target, so a crash never leaves a half-written settings or history file (convention §11.4).

use super::io_error;
use crate::error::{PlatformError, PlatformResult};
use crate::fs::{DirEntry, FileStat, FileSystem};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::UNIX_EPOCH;

/// The real file system. Stateless; share it freely.
#[derive(Clone, Copy, Debug, Default)]
pub struct NativeFileSystem;

/// Makes temporary names unique inside one process (the process id separates processes).
static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// A sibling path no other writer uses: `<name>.<pid>.<n>.tmp` next to `path`.
fn temp_sibling(path: &Path) -> PathBuf {
    let n = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let mut name = path.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    name.push(format!(".{}.{n}.tmp", std::process::id()));
    path.with_file_name(name)
}

/// Creates the parent folder of `path` when it has one that is missing.
fn ensure_parent(path: &Path) -> PlatformResult<()> {
    // A bare file name has the empty path as parent: nothing to create
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent).map_err(|e| io_error(&e, &parent.display().to_string()))?;
    }
    Ok(())
}

/// Writes `bytes` to a new temporary sibling of `path` and flushes them to disk; returns the temporary path.
fn write_temp(path: &Path, bytes: &[u8]) -> PlatformResult<PathBuf> {
    let temp = temp_sibling(path);
    let subject = path.display().to_string();
    // `create_new` never reuses a file another writer left behind
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .map_err(|e| io_error(&e, &subject))?;
    // A failed write or flush removes the partial temporary file
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    // The error is reported after the cleanup
    if let Err(e) = written {
        drop(file);
        let _ = fs::remove_file(&temp);
        // Nothing of the failed write remains
        return Err(io_error(&e, &subject));
    }
    Ok(temp)
}

impl FileSystem for NativeFileSystem {
    fn read(&self, path: &Path) -> PlatformResult<Vec<u8>> {
        fs::read(path).map_err(|e| io_error(&e, &path.display().to_string()))
    }

    fn write_atomic(&self, path: &Path, bytes: &[u8], keep_backup: bool) -> PlatformResult<()> {
        ensure_parent(path)?;
        let subject = path.display().to_string();
        // The new content is complete on disk before anything existing is touched
        let temp = write_temp(path, bytes)?;
        // The backup keeps the previous content under `<name>.bak`
        if keep_backup && path.is_file() {
            let mut backup = path.as_os_str().to_os_string();
            backup.push(".bak");
            // A backup that cannot be made stops the write: the old file stays as it was
            if let Err(e) = fs::copy(path, PathBuf::from(backup)) {
                let _ = fs::remove_file(&temp);
                return Err(io_error(&e, &subject));
            }
        }
        // The move replaces the target in one step (also on Windows)
        if let Err(e) = fs::rename(&temp, path) {
            let _ = fs::remove_file(&temp);
            return Err(io_error(&e, &subject));
        }
        Ok(())
    }

    fn write_if_absent(&self, path: &Path, bytes: &[u8]) -> PlatformResult<bool> {
        ensure_parent(path)?;
        let temp = write_temp(path, bytes)?;
        // A hard link fails when the target exists, so the file appears complete or not at all
        let linked = fs::hard_link(&temp, path);
        let _ = fs::remove_file(&temp);
        // Created now means it did not exist before
        match linked {
            Ok(()) => Ok(true),
            // Someone else created it first: left untouched
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
            Err(e) => Err(io_error(&e, &path.display().to_string())),
        }
    }

    fn append(&self, path: &Path, bytes: &[u8]) -> PlatformResult<()> {
        ensure_parent(path)?;
        let subject = path.display().to_string();
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .map_err(|e| io_error(&e, &subject))?;
        file.write_all(bytes).map_err(|e| io_error(&e, &subject))
    }

    fn copy(&self, from: &Path, to: &Path) -> PlatformResult<()> {
        ensure_parent(to)?;
        fs::copy(from, to)
            .map(|_| ())
            .map_err(|e| io_error(&e, &from.display().to_string()))
    }

    fn list(&self, path: &Path) -> PlatformResult<Vec<DirEntry>> {
        let subject = path.display().to_string();
        let mut entries = Vec::new();
        // One entry per child; an entry that vanishes while listing is skipped
        for entry in fs::read_dir(path).map_err(|e| io_error(&e, &subject))? {
            // Unreadable entries are skipped
            let Ok(entry) = entry else { continue };
            // `metadata` follows links, so a link to a folder is listed as a folder
            let is_dir = fs::metadata(entry.path()).map(|m| m.is_dir()).unwrap_or(false);
            entries.push(DirEntry {
                name: entry.file_name().to_string_lossy().into_owned(),
                is_dir,
            });
        }
        // The contract is a stable order, not the order of the disk
        entries.sort();
        Ok(entries)
    }

    fn stat(&self, path: &Path) -> PlatformResult<FileStat> {
        let meta = fs::metadata(path).map_err(|e| io_error(&e, &path.display().to_string()))?;
        // A clock before 1970 reads as 0
        let modified_ms = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
        Ok(FileStat {
            is_dir: meta.is_dir(),
            size: meta.len(),
            modified_ms,
        })
    }

    fn rename(&self, from: &Path, to: &Path) -> PlatformResult<()> {
        ensure_parent(to)?;
        fs::rename(from, to).map_err(|e| io_error(&e, &from.display().to_string()))
    }

    fn delete(&self, path: &Path) -> PlatformResult<()> {
        // `symlink_metadata` so a link is removed itself and a dangling link counts as present
        let meta = match fs::symlink_metadata(path) {
            Ok(meta) => meta,
            // A missing path is already deleted
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(io_error(&e, &path.display().to_string())),
        };
        // Folders go only when empty: never a recursive delete here
        let removed = if meta.is_dir() {
            fs::remove_dir(path)
        } else {
            fs::remove_file(path)
        };
        // A missing path at this point means someone else removed it first
        match removed {
            Ok(()) => Ok(()),
            // Removed by someone else in between
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(io_error(&e, &path.display().to_string())),
        }
    }

    fn create_dir_all(&self, path: &Path) -> PlatformResult<()> {
        fs::create_dir_all(path).map_err(|e| io_error(&e, &path.display().to_string()))
    }

    fn free_space(&self, path: &Path) -> PlatformResult<u64> {
        // The query needs an existing path: walk up to the nearest one that exists
        let mut probe = path;
        // A folder that does not exist yet is on the same volume as its nearest existing parent
        while !probe.exists() {
            // Step to the parent; no parent left means no volume was found
            match probe.parent() {
                Some(parent) => probe = parent,
                // Reached the root without an existing folder
                None => return Err(PlatformError::NotFound(path.display().to_string())),
            }
        }
        fs4::available_space(probe).map_err(|e| io_error(&e, &path.display().to_string()))
    }
}
