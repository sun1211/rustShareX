//! Fakes for the file traits: `MemoryFileSystem` (atomic-rename semantics), `ManualWatcher`, `FakePaths`.

use super::lock;
use crate::error::{PlatformError, PlatformResult};
use crate::fs::{
    DirEntry, FileStat, FileSystem, FileWatcher, Paths, WatchEvent, WatchHandle, WatchKind, WatchSink,
    WatchSpec,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

#[derive(Clone)]
struct Node {
    is_dir: bool,
    data: Vec<u8>,
    modified_ms: u64,
}

#[derive(Default)]
struct State {
    nodes: BTreeMap<PathBuf, Node>,
    failing: bool,
    free: u64,
    tick: u64,
    /// Paths moved to the fake trash, in the order they were trashed.
    trashed: Vec<PathBuf>,
}

/// A file system in memory. `write_atomic` is all-or-nothing: with failure injection on, nothing changes.
#[derive(Clone, Default)]
pub struct MemoryFileSystem {
    state: Arc<Mutex<State>>,
}

impl MemoryFileSystem {
    /// An empty file system with 1 GiB free.
    pub fn new() -> Self {
        let fs = Self::default();
        lock(&fs.state).free = 1 << 30;
        fs
    }

    /// Makes every later `write_atomic` fail (true) or succeed (false).
    pub fn set_failing(&self, failing: bool) {
        lock(&self.state).failing = failing;
    }

    /// Sets what `free_space` reports.
    pub fn set_free_space(&self, bytes: u64) {
        lock(&self.state).free = bytes;
    }

    /// Creates a file and its directories without going through the trait (test setup).
    pub fn seed(&self, path: &Path, bytes: &[u8]) {
        // Seeding creates the parent folders first.
        if let Some(parent) = path.parent() {
            let _ = self.create_dir_all(parent);
        }
        let _ = self.put(path, bytes);
    }

    /// The paths `trash` moved to the fake trash, in the order they were trashed (a trashed path also leaves the tree).
    pub fn trashed(&self) -> Vec<PathBuf> {
        lock(&self.state).trashed.clone()
    }

    /// True when the path exists.
    pub fn exists(&self, path: &Path) -> bool {
        lock(&self.state).nodes.contains_key(path)
    }

    fn put(&self, path: &Path, bytes: &[u8]) -> PlatformResult<()> {
        // A new write bumps the logical modified time.
        let mut s = lock(&self.state);
        s.tick += 1;
        let modified_ms = s.tick;
        s.nodes.insert(
            path.to_path_buf(),
            Node {
                is_dir: false,
                data: bytes.to_vec(),
                modified_ms,
            },
        );
        Ok(())
    }
}

/// Creates `path` and its missing ancestors; a file in the way is an error.
fn make_dirs(s: &mut State, path: &Path) -> PlatformResult<()> {
    // Walk from the outermost ancestor inwards.
    let mut chain: Vec<&Path> = path.ancestors().filter(|p| !p.as_os_str().is_empty()).collect();
    chain.reverse();
    // Outermost ancestor first.
    for dir in chain {
        // A file in the way is an error; existing folders stay.
        match s.nodes.get(dir) {
            // A file cannot be a parent folder.
            Some(n) if !n.is_dir => return Err(PlatformError::AlreadyExists(dir.display().to_string())),
            Some(_) => {}
            None => {
                s.nodes.insert(
                    dir.to_path_buf(),
                    Node {
                        is_dir: true,
                        data: Vec::new(),
                        modified_ms: 0,
                    },
                );
            }
        }
    }
    Ok(())
}

impl FileSystem for MemoryFileSystem {
    fn read(&self, path: &Path) -> PlatformResult<Vec<u8>> {
        let s = lock(&self.state);
        // A directory is not a readable file.
        match s.nodes.get(path) {
            None => Err(PlatformError::NotFound(path.display().to_string())),
            Some(n) if n.is_dir => Err(PlatformError::Invalid("is a directory".into())),
            Some(n) => Ok(n.data.clone()),
        }
    }

    fn write_atomic(&self, path: &Path, bytes: &[u8], keep_backup: bool) -> PlatformResult<()> {
        let mut s = lock(&self.state);
        // Failure is decided before anything changes: that is what atomic means.
        if s.failing {
            return Err(PlatformError::Io("disk full".into()));
        }
        // A directory cannot be replaced by a file.
        if s.nodes.get(path).is_some_and(|n| n.is_dir) {
            return Err(PlatformError::AlreadyExists(path.display().to_string()));
        }
        // Missing parents are created first.
        if let Some(parent) = path.parent() {
            make_dirs(&mut s, parent)?;
        }
        // The backup is the content that was there before this write.
        if keep_backup && let Some(old) = s.nodes.get(path).cloned() {
            let mut name = path.as_os_str().to_owned();
            name.push(".bak");
            s.nodes.insert(PathBuf::from(name), old);
        }
        s.tick += 1;
        let modified_ms = s.tick;
        s.nodes.insert(
            path.to_path_buf(),
            Node {
                is_dir: false,
                data: bytes.to_vec(),
                modified_ms,
            },
        );
        Ok(())
    }

    fn write_if_absent(&self, path: &Path, bytes: &[u8]) -> PlatformResult<bool> {
        // The existence check and the write happen under one lock, so two callers cannot both win.
        if self.exists(path) {
            return Ok(false);
        }
        self.write_atomic(path, bytes, false)?;
        Ok(true)
    }

    fn append(&self, path: &Path, bytes: &[u8]) -> PlatformResult<()> {
        // A missing file starts empty.
        let mut data = self.read(path).or_else(|e| {
            // Only a missing file is tolerated.
            if matches!(e, PlatformError::NotFound(_)) {
                Ok(Vec::new())
            } else {
                Err(e)
            }
        })?;
        data.extend_from_slice(bytes);
        self.write_atomic(path, &data, false)
    }

    fn copy(&self, from: &Path, to: &Path) -> PlatformResult<()> {
        let data = self.read(from)?;
        self.write_atomic(to, &data, false)
    }

    fn list(&self, path: &Path) -> PlatformResult<Vec<DirEntry>> {
        let s = lock(&self.state);
        // Only a directory can be listed.
        if !s.nodes.get(path).is_some_and(|n| n.is_dir) {
            return Err(PlatformError::NotFound(path.display().to_string()));
        }
        let mut out: Vec<DirEntry> = s
            .nodes
            .iter()
            .filter(|(p, _)| p.parent() == Some(path))
            .map(|(p, n)| DirEntry {
                name: p
                    .file_name()
                    .map(|f| f.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                is_dir: n.is_dir,
            })
            .collect();
        out.sort();
        Ok(out)
    }

    fn stat(&self, path: &Path) -> PlatformResult<FileStat> {
        let s = lock(&self.state);
        s.nodes
            .get(path)
            .map(|n| FileStat {
                is_dir: n.is_dir,
                size: n.data.len() as u64,
                modified_ms: n.modified_ms,
            })
            .ok_or_else(|| PlatformError::NotFound(path.display().to_string()))
    }

    fn rename(&self, from: &Path, to: &Path) -> PlatformResult<()> {
        let mut s = lock(&self.state);
        // Only an existing source can move.
        if !s.nodes.contains_key(from) {
            // Nothing to rename.
            return Err(PlatformError::NotFound(from.display().to_string()));
        }
        // An existing directory at the target is never replaced.
        if s.nodes.get(to).is_some_and(|n| n.is_dir) {
            return Err(PlatformError::AlreadyExists(to.display().to_string()));
        }
        // The target's folder is created like for a write.
        if let Some(parent) = to.parent() {
            make_dirs(&mut s, parent)?;
        }
        // Move the node and everything below it.
        let moved: Vec<PathBuf> = s.nodes.keys().filter(|p| p.starts_with(from)).cloned().collect();
        // Each moved node is re-keyed under the new root.
        for old in moved {
            // Strip the old root, join the new one.
            if let Some(node) = s.nodes.remove(&old)
                && let Ok(rest) = old.strip_prefix(from)
            {
                s.nodes.insert(to.join(rest), node);
            }
        }
        Ok(())
    }

    fn delete(&self, path: &Path) -> PlatformResult<()> {
        let mut s = lock(&self.state);
        // A missing path is already deleted.
        if !s.nodes.contains_key(path) {
            return Ok(());
        }
        // A directory must be empty, like `rmdir`.
        if s.nodes.keys().any(|p| p.parent() == Some(path)) {
            return Err(PlatformError::Io("directory not empty".into()));
        }
        s.nodes.remove(path);
        Ok(())
    }

    fn trash(&self, path: &Path) -> PlatformResult<()> {
        let mut s = lock(&self.state);
        // A missing path is not an error and is not listed: there was nothing to move.
        if !s.nodes.contains_key(path) {
            return Ok(());
        }
        // The node leaves the tree together with everything below it (a trashed folder takes its content along).
        s.nodes.retain(|p, _| !p.starts_with(path));
        // The path is remembered, so a test can tell "moved to the trash" from "deleted for good".
        s.trashed.push(path.to_path_buf());
        Ok(())
    }

    fn create_dir_all(&self, path: &Path) -> PlatformResult<()> {
        make_dirs(&mut lock(&self.state), path)
    }

    fn free_space(&self, _path: &Path) -> PlatformResult<u64> {
        Ok(lock(&self.state).free)
    }
}

type Sinks = Vec<(PathBuf, WatchSpec, WatchSink)>;

/// A watcher the test drives with `emit`; dropping the handle stops delivery.
#[derive(Clone, Default)]
pub struct ManualWatcher {
    sinks: Arc<Mutex<Sinks>>,
    next: Arc<Mutex<u64>>,
    live: Arc<Mutex<Vec<u64>>>,
    ids: Arc<Mutex<Vec<u64>>>,
}

struct Handle {
    id: u64,
    live: Arc<Mutex<Vec<u64>>>,
}

impl WatchHandle for Handle {}

impl Drop for Handle {
    fn drop(&mut self) {
        lock(&self.live).retain(|i| *i != self.id);
    }
}

impl ManualWatcher {
    /// A watcher with nothing watched.
    pub fn new() -> Self {
        Self::default()
    }

    /// Reports a change to every live watch whose folder contains `path` and whose filter matches (any depth when recursive).
    pub fn emit(&self, path: &Path, kind: WatchKind) {
        let sinks = lock(&self.sinks);
        let live = lock(&self.live).clone();
        let ids = lock(&self.ids).clone();
        // The index of a sink is its position; only live ones deliver.
        for (i, (folder, spec, sink)) in sinks.iter().enumerate() {
            // A recursive watch takes any depth below its folder, a flat one only the direct children
            let inside = if spec.recursive {
                path.starts_with(folder)
            } else {
                path.parent() == Some(folder.as_path())
            };
            let name = path
                .file_name()
                .map(|f| f.to_string_lossy().into_owned())
                .unwrap_or_default();
            // Deliver only for live watches in the folder passing the filter.
            if ids.get(i).is_some_and(|id| live.contains(id)) && inside && spec.matches(&name) {
                sink(WatchEvent {
                    path: path.to_path_buf(),
                    kind,
                });
            }
        }
    }
}

impl FileWatcher for ManualWatcher {
    fn watch(
        &self,
        folder: &Path,
        spec: &WatchSpec,
        sink: WatchSink,
    ) -> PlatformResult<Box<dyn WatchHandle>> {
        // Ids and sinks stay in step so a handle can switch its watch off.
        let id = {
            let mut next = lock(&self.next);
            *next += 1;
            *next
        };
        lock(&self.sinks).push((folder.to_path_buf(), spec.clone(), sink));
        lock(&self.ids).push(id);
        lock(&self.live).push(id);
        Ok(Box::new(Handle {
            id,
            live: self.live.clone(),
        }))
    }
}

/// Fixed folders under one root, for tests.
#[derive(Clone, Debug)]
pub struct FakePaths {
    root: PathBuf,
}

impl FakePaths {
    /// Folders below `root`.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }
}

impl Paths for FakePaths {
    fn documents(&self) -> PathBuf {
        self.root.join("documents")
    }
    fn config(&self) -> PathBuf {
        self.root.join("config")
    }
    fn data(&self) -> PathBuf {
        self.root.join("data")
    }
    fn cache(&self) -> PathBuf {
        self.root.join("cache")
    }
    fn temp(&self) -> PathBuf {
        self.root.join("temp")
    }
    fn executable_dir(&self) -> PathBuf {
        self.root.join("bin")
    }
}
