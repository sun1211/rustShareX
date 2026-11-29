//! `FileWatcher`: reports files that appear, change or disappear in one folder (the "watch folder" feature).
//!
//! Original: `FileSystemWatcher` in `ShareX.HelpersLib`. Ported from: `$TS packages/node/src/parcel-file-watcher.ts`.
//! The OS reports one write as several events (create, modify, attribute change), so events are coalesced per path
//! over a short quiet window and each path is reported once. Dropping the handle stops the watch; nothing is
//! delivered after that.

use super::io_error;
use crate::error::{PlatformError, PlatformResult};
use crate::fs::{FileWatcher, WatchEvent, WatchHandle, WatchKind, WatchSink, WatchSpec};
use notify::{EventKind, RecursiveMode, Watcher};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

/// How long a path must stay quiet before its event is delivered.
const QUIET_WINDOW: Duration = Duration::from_millis(120);

/// Watches folders with the OS notification API (FSEvents, inotify, ReadDirectoryChangesW).
#[derive(Clone, Copy, Debug, Default)]
pub struct NativeFileWatcher;

/// Keeps the watch alive; dropping it stops the OS watch and the delivery thread.
struct Handle {
    stopped: Arc<AtomicBool>,
    _watcher: notify::RecommendedWatcher,
}

impl WatchHandle for Handle {}

impl Drop for Handle {
    fn drop(&mut self) {
        // Set before the watcher goes away so a half-collected batch is dropped, not delivered
        self.stopped.store(true, Ordering::SeqCst);
    }
}

/// The kind of one OS event, or `None` for events that are not about content (access, metadata only).
fn kind_of(kind: &EventKind) -> Option<WatchKind> {
    match kind {
        EventKind::Create(_) => Some(WatchKind::Created),
        EventKind::Modify(_) => Some(WatchKind::Changed),
        EventKind::Remove(_) => Some(WatchKind::Removed),
        EventKind::Access(_) | EventKind::Any | EventKind::Other => None,
    }
}

/// Folds a later event of the same path into the pending one.
fn merge(pending: WatchKind, next: WatchKind) -> WatchKind {
    match (pending, next) {
        // A file created and then written is still a creation
        (WatchKind::Created, WatchKind::Changed) => WatchKind::Created,
        // A file that is gone is gone, whatever came before
        (_, WatchKind::Removed) => WatchKind::Removed,
        // Removed then created again is a replacement
        (WatchKind::Removed, WatchKind::Created) => WatchKind::Changed,
        (_, next) => next,
    }
}

impl FileWatcher for NativeFileWatcher {
    fn watch(
        &self,
        folder: &Path,
        spec: &WatchSpec,
        sink: WatchSink,
    ) -> PlatformResult<Box<dyn WatchHandle>> {
        let subject = folder.display().to_string();
        // The OS reports canonical paths (`/private/var` on macOS): events are mapped back onto `folder`
        let canonical = std::fs::canonicalize(folder).map_err(|e| io_error(&e, &subject))?;
        // Only folders can be watched
        if !canonical.is_dir() {
            return Err(PlatformError::Invalid(format!("{subject} is not a folder")));
        }
        let (events, incoming) = mpsc::channel::<(PathBuf, WatchKind)>();
        // Subfolders only when asked
        let mode = if spec.recursive {
            RecursiveMode::Recursive
        } else {
            RecursiveMode::NonRecursive
        };
        let mut watcher = notify::recommended_watcher(move |result: notify::Result<notify::Event>| {
            // A watcher error carries no path to report; the next event still arrives
            let Ok(event) = result else { return };
            // Events that are not about content are skipped
            let Some(kind) = kind_of(&event.kind) else { return };
            // One event per changed path
            for path in event.paths {
                let _ = events.send((path, kind));
            }
        })
        .map_err(|e| PlatformError::Io(format!("watch {subject}: {e}")))?;
        watcher
            .watch(&canonical, mode)
            .map_err(|e| PlatformError::Io(format!("watch {subject}: {e}")))?;
        let stopped = Arc::new(AtomicBool::new(false));
        let flag = stopped.clone();
        let (root, folder, spec) = (canonical, folder.to_path_buf(), spec.clone());
        // The delivery thread ends when the watcher (the only sender) is dropped
        std::thread::spawn(move || {
            let mut pending: BTreeMap<PathBuf, WatchKind> = BTreeMap::new();
            // Collect, wait for quiet, deliver
            loop {
                // A new event joins the batch; silence ends it
                match incoming.recv_timeout(QUIET_WINDOW) {
                    Ok((path, kind)) => {
                        // Direct children, or any depth when recursive, and only names passing the filter
                        let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
                        // A recursive watch accepts any depth, otherwise only the direct children
                        let inside = if spec.recursive {
                            path.starts_with(&root)
                        } else {
                            path.parent() == Some(root.as_path())
                        };
                        // Other folders and other names are not ours
                        if inside && name.is_some_and(|n| spec.matches(&n)) {
                            let merged = pending.get(&path).map_or(kind, |old| merge(*old, kind));
                            pending.insert(path, merged);
                        }
                    }
                    // A quiet window: the collected paths are complete
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        // Oldest path first
                        for (path, kind) in std::mem::take(&mut pending) {
                            // A stopped watch delivers nothing more
                            if flag.load(Ordering::SeqCst) {
                                return;
                            }
                            // Folders are not files of interest (removed paths cannot be checked and pass)
                            if kind != WatchKind::Removed && path.is_dir() {
                                continue;
                            }
                            let relative = path.strip_prefix(&root).map(Path::to_path_buf).unwrap_or(path);
                            sink(WatchEvent {
                                path: folder.join(relative),
                                kind,
                            });
                        }
                    }
                    // The watcher is gone: the handle was dropped
                    Err(mpsc::RecvTimeoutError::Disconnected) => return,
                }
            }
        });
        Ok(Box::new(Handle {
            stopped,
            _watcher: watcher,
        }))
    }
}
