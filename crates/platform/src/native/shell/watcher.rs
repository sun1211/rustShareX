//! `FileWatcher`: reports files that appear, change or disappear in one folder (the "watch folder" feature).
//!
//! Original: `FileSystemWatcher` in `ShareX.HelpersLib`. Ported from: `$TS packages/node/src/parcel-file-watcher.ts`.
//! The OS reports one write as several events (create, modify, attribute change), so events are coalesced per path
//! over a short quiet window and each path is reported once. Dropping the handle stops the watch; nothing is
//! delivered after that.
//!
//! The OS also repeats itself, and the quiet window cannot see that (the repeat comes after the window has closed).
//! Measured on macOS FSEvents: (1) in the first second of a watch the same creation batch can arrive a second time,
//! 10 to 490 ms after the first; (2) a later write to a file that was already reported arrives with the creation flag
//! again, because FSEvents keeps the flags of a path. Watch folders upload a file when it is reported `Created`, so
//! either repeat would upload it twice. Each watch therefore remembers what it reported: per path, the size and the
//! modified time the file had when the report was made (read from the OS at that moment, never guessed from timing).
//!
//! - an event for a file whose size and modified time are the same as when it was last reported is an OS repeat and is
//!   dropped;
//! - an event for a file that was reported before and has been written since is reported as `Changed`, whatever flag
//!   the OS carries, so a file is `Created` once;
//! - a path that was removed (or can no longer be found) is forgotten, so a file created again under that name is
//!   `Created` again.
//!
//! The memory is per watch and bounded (`MAX_REMEMBERED_FILES`); when it is full the path reported longest ago is
//! forgotten first, which can only make a very old file read as `Created` again, never lose an event.

use super::io_error;
use crate::error::{PlatformError, PlatformResult};
use crate::fs::{FileWatcher, WatchEvent, WatchHandle, WatchKind, WatchSink, WatchSpec};
use notify::{EventKind, RecursiveMode, Watcher};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, SystemTime};

/// The next event for the delivery thread. With nothing collected yet it blocks until an event (or the end of the watch)
/// arrives, with no timeout and so no wake-up of its own; with paths pending it waits one `quiet` window, and silence ends
/// the batch.
pub(super) fn wait_for_event(
    incoming: &mpsc::Receiver<(PathBuf, WatchKind)>,
    batch_is_empty: bool,
    quiet: Duration,
) -> Result<(PathBuf, WatchKind), mpsc::RecvTimeoutError> {
    // Nothing pending: there is no batch to close, so no timer is needed
    if batch_is_empty {
        return incoming.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected);
    }
    incoming.recv_timeout(quiet)
}

/// How long a path must stay quiet before its event is delivered.
const QUIET_WINDOW: Duration = Duration::from_millis(120);

/// How many reported files one watch remembers. A watch folder collects screenshots for days, so the memory must not
/// grow with them; the file reported longest ago is forgotten first once the limit is passed.
const MAX_REMEMBERED_FILES: usize = 4096;

/// What the OS says about a file at one moment: enough to tell a repeated event from a real write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FileState {
    /// Size in bytes.
    size: u64,
    /// Last write; `None` on a file system that does not keep one.
    modified: Option<SystemTime>,
}

/// The state of the file at `path` now, or `None` when the OS cannot show it (gone, renamed away, no access).
fn file_state(path: &Path) -> Option<FileState> {
    // `metadata` follows links, like the folder check of the delivery loop
    let meta = std::fs::metadata(path).ok()?;
    Some(FileState {
        size: meta.len(),
        modified: meta.modified().ok(),
    })
}

/// What one watch has already reported: the file state at the time of each report, oldest report first to go.
#[derive(Default)]
struct Reported {
    /// Path to the state it had when reported, and the order number of that report.
    files: BTreeMap<PathBuf, (FileState, u64)>,
    /// The order number the next report gets.
    counter: u64,
}

impl Reported {
    /// Records that `path` was reported while it was in `state`; the oldest report goes when the memory is full.
    fn remember(&mut self, path: &Path, state: FileState) {
        // A later report always has a higher number than an earlier one
        self.counter = self.counter.saturating_add(1);
        self.files.insert(path.to_path_buf(), (state, self.counter));
        // Over the limit: forget the path reported longest ago (never the one just recorded)
        if self.files.len() > MAX_REMEMBERED_FILES {
            let oldest = self
                .files
                .iter()
                .min_by_key(|(_, (_, order))| *order)
                .map(|(path, _)| path.clone());
            // `oldest` is always found because the map is not empty here
            if let Some(oldest) = oldest {
                self.files.remove(&oldest);
            }
        }
    }

    /// What to report for `path` whose batch says `kind` while the file is in `now` (`None`: the OS cannot show it).
    /// `None` means the event is an OS repeat and is dropped.
    fn judge(&mut self, path: &Path, kind: WatchKind, now: Option<FileState>) -> Option<WatchKind> {
        // A removed file is forgotten, so the same name created again is a creation again
        if kind == WatchKind::Removed {
            self.files.remove(path);
            return Some(kind);
        }
        // A file the OS cannot show any more (deleted or renamed away since the event) is forgotten too, and its event
        // passes as it always did
        let Some(now) = now else {
            self.files.remove(path);
            return Some(kind);
        };
        // What was reported for this path before decides whether this event says anything new
        match self.files.get(path).map(|(before, _)| *before) {
            // Never reported: the event is what the OS said
            None => {
                self.remember(path, now);
                Some(kind)
            }
            // Same size and same modified time as at the last report: the OS repeated itself, nothing was written
            Some(before) if before == now => None,
            // Written since the last report: a change, even when the OS flags it as a creation again
            Some(_) => {
                self.remember(path, now);
                Some(WatchKind::Changed)
            }
        }
    }
}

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

/// Every file in `folder` and its subfolders; a folder that cannot be read has none. Links to folders are not followed, so
/// a link to a parent cannot make this endless.
fn files_below(folder: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut folders = vec![folder.to_path_buf()];
    // Depth does not matter for the result, so a plain stack of folders is enough
    while let Some(next) = folders.pop() {
        // Gone again or not readable: nothing to list
        let Ok(entries) = std::fs::read_dir(&next) else {
            continue;
        };
        // One entry is a folder to look into or a file
        for entry in entries.flatten() {
            // `file_type` does not follow links
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => folders.push(entry.path()),
                Ok(_) => files.push(entry.path()),
                Err(_) => {}
            }
        }
    }
    files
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
            // What this watch has reported so far (it lives and dies with the delivery thread)
            let mut reported = Reported::default();
            // Subfolders that appeared in this batch (recursive watches only)
            let mut new_folders: Vec<PathBuf> = Vec::new();
            // Collect, wait for quiet, deliver
            loop {
                let nothing_yet = pending.is_empty() && new_folders.is_empty();
                // A new event joins the batch; silence ends it (an empty batch has nothing to end, so it just waits)
                match wait_for_event(&incoming, nothing_yet, QUIET_WINDOW) {
                    Ok((path, kind)) => {
                        // Direct children, or any depth when recursive, and only names passing the filter
                        let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
                        // A recursive watch accepts any depth, otherwise only the direct children
                        let inside = if spec.recursive {
                            path.starts_with(&root)
                        } else {
                            path.parent() == Some(root.as_path())
                        };
                        // WORKAROUND: inotify watches a new subfolder only after it was created, so files written into it at once
                        // are never announced; the folder is listed when the batch closes
                        let new_folder =
                            spec.recursive && kind == WatchKind::Created && inside && path.is_dir();
                        // Kept apart from the files: a folder itself is never reported
                        if new_folder {
                            new_folders.push(path.clone());
                        }
                        // Other folders and other names are not ours
                        if inside && name.is_some_and(|n| spec.matches(&n)) {
                            let merged = pending.get(&path).map_or(kind, |old| merge(*old, kind));
                            pending.insert(path, merged);
                        }
                    }
                    // A quiet window: the collected paths are complete
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        // Files that were already in a new subfolder when the OS began to watch it have no event of their own
                        for path in new_folders.drain(..).flat_map(|folder| files_below(&folder)) {
                            let wanted = path
                                .file_name()
                                .is_some_and(|n| spec.matches(&n.to_string_lossy()));
                            // Only names passing the filter; an event that did arrive for the file is kept as it is
                            if wanted {
                                pending.entry(path).or_insert(WatchKind::Created);
                            }
                        }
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
                            // The file as the OS shows it now; a removed path has no state to read
                            let now = if kind == WatchKind::Removed {
                                None
                            } else {
                                file_state(&path)
                            };
                            // An OS repeat of something already reported is dropped; a write after a report is a change
                            let Some(kind) = reported.judge(&path, kind, now) else {
                                continue;
                            };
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
