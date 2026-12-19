//! Files: `FileSystem`, `FileWatcher`, `Paths` (architect §7.11).
//!
//! Original: `System.IO` calls in `ShareX.HelpersLib` (`FileHelpers`, `FileSystemWatcher`) and `Application` paths.
//! Ported from: `$TS packages/core/src/interfaces/system.ts` (FileSystem, FileWatcher, Paths).

use crate::error::{PlatformError, PlatformResult};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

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
    /// Moves a file or folder to the OS trash (the Recycle Bin, the macOS Trash); a path that does not exist is not an
    /// error. It never deletes for good, and on failure leaves the path untouched.
    /// Original: `FileHelpers.DeleteFile(path, sendToRecycleBin: true)`.
    fn trash(&self, path: &Path) -> PlatformResult<()>;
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

/// What a watch reports: which file names, and whether subfolders count.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WatchSpec {
    /// Wildcard on the file name only (`*` any run, `?` one char, case-insensitive); empty or `*.*` matches all.
    pub filter: String,
    /// Also report files in subfolders.
    pub recursive: bool,
}

impl WatchSpec {
    /// A spec for the direct children whose name matches `filter`.
    pub fn new(filter: &str) -> Self {
        Self {
            filter: filter.to_owned(),
            recursive: false,
        }
    }

    /// The same spec, reporting subfolders too.
    pub fn recursive(mut self, recursive: bool) -> Self {
        self.recursive = recursive;
        self
    }

    /// Whether a file called `name` passes the filter.
    pub fn matches(&self, name: &str) -> bool {
        name_matches(name, &self.filter)
    }
}

/// Wildcard match of a bare file name: `*` any run, `?` one char, case-insensitive; empty or `*.*` matches all.
/// Ported from: `$TS packages/core/src/features/watch-folders` `matchesWatchFilter` (F-WF-02).
pub fn name_matches(name: &str, filter: &str) -> bool {
    // An empty filter and the classic "all files" pattern match everything
    if filter.is_empty() || filter == "*.*" {
        return true;
    }
    let name: Vec<char> = name.to_lowercase().chars().collect();
    let pattern: Vec<char> = filter.to_lowercase().chars().collect();
    // Iterative wildcard match: remember the last `*` and the name position it covers up to
    let (mut n, mut p) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    // Walk the name once, backing up to the last star on a mismatch
    while n < name.len() {
        // A `?` or an equal char consumes one char of each
        if p < pattern.len() && (pattern[p] == '?' || pattern[p] == name[n]) {
            n += 1;
            p += 1;
        // A `*` is remembered and first matches nothing
        } else if p < pattern.len() && pattern[p] == '*' {
            star = Some((p, n));
            p += 1;
        // A mismatch retries the last `*` one char further
        } else if let Some((sp, sn)) = star {
            p = sp + 1;
            n = sn + 1;
            star = Some((sp, sn + 1));
        // No `*` to fall back on: no match
        } else {
            return false; // no star to retry: the name does not match
        }
    }
    // Trailing `*`s match the empty rest
    while p < pattern.len() && pattern[p] == '*' {
        p += 1;
    }
    p == pattern.len()
}

/// Folder watching (the `watch-folders` feature).
pub trait FileWatcher: Send + Sync {
    /// Watches `folder` for files that pass `spec` and sends events to `sink`.
    fn watch(&self, folder: &Path, spec: &WatchSpec, sink: WatchSink)
    -> PlatformResult<Box<dyn WatchHandle>>;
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

/// The bytes of a whole file, shared and read-only; the file's view is released when the last handle is dropped.
/// It is the type of egui's font `Blob`, so a mapped font goes to the UI without a copy.
pub type MappedFile = Arc<dyn AsRef<[u8]> + Send + Sync>;

/// The bytes of a big read-only file (a 7.9 MB system font) without a copy on the heap where the OS can map it: clean
/// file pages are not part of the process footprint (plan v6 card L6).
pub trait FileMapper: Send + Sync {
    /// The file's bytes, valid while the returned handle (or a clone) lives; `NotFound` when absent. The file must not
    /// shrink while the handle lives, so only files nobody writes (system fonts) are mapped.
    fn map(&self, path: &Path) -> PlatformResult<MappedFile>;
}

/// A [`FileMapper`] that reads the whole file into a `Vec`: the mapper of tests and tools, and the reference the
/// mapping mapper is compared with.
#[derive(Clone, Copy, Debug, Default)]
pub struct ReadingFileMapper;

impl FileMapper for ReadingFileMapper {
    fn map(&self, path: &Path) -> PlatformResult<MappedFile> {
        // A missing file is `NotFound`; any other failure keeps the OS message
        match std::fs::read(path) {
            Ok(bytes) => Ok(Arc::new(bytes)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                Err(PlatformError::NotFound(path.display().to_string()))
            }
            Err(error) => Err(PlatformError::Io(format!("{}: {error}", path.display()))),
        }
    }
}
