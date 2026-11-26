//! Files: `FileSystem`, `FileWatcher`, `Paths` (architect §7.11).
//!
//! Original: `System.IO` calls in `ShareX.HelpersLib` (`FileHelpers`, `FileSystemWatcher`) and `Application` paths.
//! Ported from: `$TS packages/core/src/interfaces/system.ts` (FileSystem, FileWatcher, Paths).

use crate::error::PlatformResult;
use std::path::{Path, PathBuf};

/// What `stat` reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileStat {
    /// True for a directory.
    pub is_dir: bool,
    /// Size in bytes (0 for a directory).
    pub size: u64,
    /// Last write, milliseconds since the Unix epoch.
    pub modified_ms: u64,
}

/// One child of a directory.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DirEntry {
    /// File name without the directory.
    pub name: String,
    /// True for a directory.
    pub is_dir: bool,
}

/// Blocking file access. Implementations must make `write_atomic` all-or-nothing.
pub trait FileSystem: Send + Sync {
    /// The whole file.
    fn read(&self, path: &Path) -> PlatformResult<Vec<u8>>;
    /// Writes through a temporary file and a rename, so a reader sees the old or the new content. Missing parent
    /// directories are created. With `keep_backup` the old content stays as `<path>.bak`.
    fn write_atomic(&self, path: &Path, bytes: &[u8], keep_backup: bool) -> PlatformResult<()>;
    /// Creates the file only when the name is free; true when it was created, false when it already existed and
    /// was left untouched (collision-free names for captures).
    fn write_if_absent(&self, path: &Path, bytes: &[u8]) -> PlatformResult<bool>;
    /// Appends to a file, creating it (and its parents) when missing (log files).
    fn append(&self, path: &Path, bytes: &[u8]) -> PlatformResult<()>;
    /// Copies a file; an existing target is replaced.
    fn copy(&self, from: &Path, to: &Path) -> PlatformResult<()>;
    /// Children of a directory, sorted by name.
    fn list(&self, path: &Path) -> PlatformResult<Vec<DirEntry>>;
    /// Metadata; `NotFound` when absent.
    fn stat(&self, path: &Path) -> PlatformResult<FileStat>;
    /// Moves a file or directory; an existing file at `to` is replaced, an existing directory is not.
    fn rename(&self, from: &Path, to: &Path) -> PlatformResult<()>;
    /// Deletes a file or an empty directory; a path that does not exist is not an error.
    fn delete(&self, path: &Path) -> PlatformResult<()>;
    /// Creates a directory and its missing parents; succeeds when it exists.
    fn create_dir_all(&self, path: &Path) -> PlatformResult<()>;
    /// Free bytes on the volume of `path`.
    fn free_space(&self, path: &Path) -> PlatformResult<u64>;
}

/// What happened to a watched file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WatchKind {
    /// A file appeared.
    Created,
    /// A file changed.
    Changed,
    /// A file went away.
    Removed,
}

/// One change in a watched folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WatchEvent {
    /// The file.
    pub path: PathBuf,
    /// What happened.
    pub kind: WatchKind,
}

/// Receives watch events; called on a platform thread, so it must only post to the inbox.
pub type WatchSink = Box<dyn Fn(WatchEvent) + Send + Sync>;

/// Stops a watch when dropped.
pub trait WatchHandle: Send {}

/// Folder watching (the `watch-folders` feature).
pub trait FileWatcher: Send + Sync {
    /// Watches `folder` for files whose name ends with `suffix` (empty: all) and sends events to `sink`.
    fn watch(&self, folder: &Path, suffix: &str, sink: WatchSink) -> PlatformResult<Box<dyn WatchHandle>>;
}

/// Well-known folders.
pub trait Paths: Send + Sync {
    /// The user's documents folder.
    fn documents(&self) -> PathBuf;
    /// Per-user configuration folder.
    fn config(&self) -> PathBuf;
    /// Per-user data folder (history, uploads).
    fn data(&self) -> PathBuf;
    /// Per-user cache folder.
    fn cache(&self) -> PathBuf;
    /// Temporary folder.
    fn temp(&self) -> PathBuf;
    /// Folder of the running executable.
    fn executable_dir(&self) -> PathBuf;
}
