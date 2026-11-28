//! Viewer sessions: which pictures a viewer window steps through. Original: `ImageViewer` constructors and
//! `$TS packages/core/src/services/image-viewer-service.ts`.

use crate::rules::is_viewer_image_path;
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use sx_platform::dialogs::{Dialogs, FileDialogOptions};
use sx_platform::fs::FileSystem;

/// What to open.
#[derive(Clone, Debug)]
pub enum ViewerRequest {
    /// One file: its folder's pictures are listed and the file selected.
    File(String),
    /// A list with the selected index.
    Files {
        /// The paths.
        files: Vec<String>,
        /// The selected one.
        index: usize,
    },
    /// An empty viewer that asks for a file.
    Empty,
    /// A picture held in memory (it has no file).
    Data {
        /// Name for the status line.
        name: String,
        /// Encoded picture.
        bytes: Arc<[u8]>,
    },
}

/// The files and the selected index of a viewer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewerSession {
    /// Picture paths (empty for the empty viewer and for in-memory data).
    pub files: Vec<String>,
    /// Selected position.
    pub index: usize,
}

/// One stored session.
struct Stored {
    session: ViewerSession,
    data: Option<(String, Arc<[u8]>)>,
}

/// Everything behind the lock.
#[derive(Default)]
struct Inner {
    sessions: BTreeMap<u64, Stored>,
    next_id: u64,
    current: Option<u64>,
    generation: u64,
}

/// What the window last drew, for the e2e probe (no picture or path is kept).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ViewerProbe {
    /// Zoom factor of the shown picture (1 = fit).
    pub zoom: f64,
    /// The window's outer rectangle: x, y, width, height in points.
    pub window: Option<[f32; 4]>,
    /// The monitor's size in points.
    pub monitor: Option<[f32; 2]>,
}

/// Callback that wakes the UI after a state change.
type Waker = Arc<dyn Fn() + Send + Sync>;

/// Shared viewer state; cheap to clone.
#[derive(Clone, Default)]
pub struct ViewerHub {
    inner: Arc<Mutex<Inner>>,
    waker: Arc<Mutex<Option<Waker>>>,
    // Written every frame by the window, so it is kept apart from the state that wakes the UI
    probe: Arc<Mutex<ViewerProbe>>,
}

/// Locks, ignoring poison.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Splits a name into text and number runs and compares the runs: text without case, numbers by value.
fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    // Compares digit runs by value and the rest by character
    loop {
        // The shorter name sorts first
        let (Some(&x), Some(&y)) = (a.peek(), b.peek()) else {
            return a.peek().is_some().cmp(&b.peek().is_some());
        };
        // Two digit runs compare by value, then by length (leading zeros)
        if x.is_ascii_digit() && y.is_ascii_digit() {
            let mut na = String::new();
            // Collects the digits of the left run
            while let Some(c) = a.next_if(char::is_ascii_digit) {
                na.push(c);
            }
            let mut nb = String::new();
            // Collects the digits of the right run
            while let Some(c) = b.next_if(char::is_ascii_digit) {
                nb.push(c);
            }
            let (ta, tb) = (na.trim_start_matches('0'), nb.trim_start_matches('0'));
            let order = ta.len().cmp(&tb.len()).then_with(|| ta.cmp(tb));
            // Different numbers decide the order
            if order != Ordering::Equal {
                // The numeric order wins
                return order;
            }
            continue;
        }
        // Otherwise one character without case
        let order = x.to_lowercase().cmp(y.to_lowercase());
        // Different characters decide the order
        if order != Ordering::Equal {
            // The character order wins
            return order;
        }
        a.next();
        b.next();
    }
}

/// Whether the path is an existing file the viewer opens.
fn is_viewable_file(fs: &dyn FileSystem, path: &str) -> bool {
    is_viewer_image_path(path) && fs.stat(Path::new(path)).is_ok_and(|s| !s.is_dir)
}

impl ViewerHub {
    /// An empty hub.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the callback that wakes the UI after a change from another thread.
    pub fn set_waker(&self, waker: Arc<dyn Fn() + Send + Sync>) {
        *lock(&self.waker) = Some(waker);
    }

    /// Bumps the change counter and wakes the UI.
    fn changed(&self, inner: &mut Inner) {
        inner.generation += 1;
        let waker = lock(&self.waker).clone();
        // Wakes the UI (when it is attached) so it redraws the new state
        if let Some(wake) = waker {
            wake();
        }
    }

    /// How many changes happened.
    pub fn generation(&self) -> u64 {
        lock(&self.inner).generation
    }

    /// The pictures of the file's folder in natural order with the file selected; the file alone when unreadable.
    fn list_folder(fs: &dyn FileSystem, file: &str) -> ViewerSession {
        let alone = ViewerSession {
            files: vec![file.to_owned()],
            index: 0,
        };
        let path = Path::new(file);
        // A file without a folder cannot be listed
        let Some(dir) = path.parent() else {
            return alone;
        };
        // An unreadable folder shows the file alone
        let Ok(entries) = fs.list(dir) else {
            return alone;
        };
        let mut names: Vec<String> = entries
            .into_iter()
            .filter(|e| !e.is_dir && is_viewer_image_path(&e.name))
            .map(|e| e.name)
            .collect();
        names.sort_by(|a, b| natural_cmp(a, b));
        let wanted = path
            .file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        // The file is found without regard to case; a missing one is shown alone
        let Some(index) = names.iter().position(|n| n.to_lowercase() == wanted) else {
            return alone;
        };
        let files = names
            .iter()
            .map(|n| dir.join(n).to_string_lossy().into_owned())
            .collect();
        ViewerSession { files, index }
    }

    /// Opens a viewer; `None` when nothing is viewable.
    pub fn open(&self, fs: &dyn FileSystem, request: ViewerRequest) -> Option<u64> {
        // A file opens with its folder, in-memory data opens alone
        let (session, data) = match request {
            ViewerRequest::File(file) => {
                // Only an existing picture file opens
                if !is_viewable_file(fs, &file) {
                    return None;
                }
                (Self::list_folder(fs, &file), None)
            }
            ViewerRequest::Files { files, index } => {
                let selected = files.get(index).cloned();
                let kept: Vec<String> = files.into_iter().filter(|f| is_viewable_file(fs, f)).collect();
                // Nothing left to show
                if kept.is_empty() {
                    return None;
                }
                // The selection follows its file, else it is clamped
                let at = selected.and_then(|s| kept.iter().position(|f| *f == s));
                let index = at.unwrap_or(index.min(kept.len() - 1));
                (ViewerSession { files: kept, index }, None)
            }
            ViewerRequest::Empty => (
                ViewerSession {
                    files: Vec::new(),
                    index: 0,
                },
                None,
            ),
            ViewerRequest::Data { name, bytes } => (
                ViewerSession {
                    files: Vec::new(),
                    index: 0,
                },
                Some((name, bytes)),
            ),
        };
        let mut inner = lock(&self.inner);
        inner.next_id += 1;
        let id = inner.next_id;
        inner.sessions.insert(id, Stored { session, data });
        inner.current = Some(id);
        self.changed(&mut inner);
        Some(id)
    }

    /// The session of a viewer.
    pub fn session(&self, id: u64) -> Option<ViewerSession> {
        lock(&self.inner).sessions.get(&id).map(|s| s.session.clone())
    }

    /// The viewer the window shows (the newest open one).
    pub fn current(&self) -> Option<u64> {
        lock(&self.inner).current
    }

    /// The in-memory picture's name.
    pub fn data_name(&self, id: u64) -> Option<String> {
        lock(&self.inner)
            .sessions
            .get(&id)
            .and_then(|s| s.data.as_ref().map(|d| d.0.clone()))
    }

    /// Moves the selection (the window calls this after a navigation).
    pub fn select(&self, id: u64, index: usize) {
        let mut inner = lock(&self.inner);
        // Selecting in a closed session does nothing
        if let Some(stored) = inner.sessions.get_mut(&id) {
            stored.session.index = index.min(stored.session.files.len().saturating_sub(1));
        }
        self.changed(&mut inner);
    }

    /// The empty viewer asks for a file: the picture's folder becomes the list. `None` when cancelled or not a picture.
    pub fn pick(&self, fs: &dyn FileSystem, dialogs: &dyn Dialogs, id: u64) -> Option<ViewerSession> {
        let options = FileDialogOptions {
            title: "Open image".to_owned(),
            directory: None,
            extensions: sx_pipeline_plan::TASK_IMAGE_EXTENSIONS
                .iter()
                .map(|e| (*e).to_owned())
                .collect(),
            file_name: None,
        };
        let picked: PathBuf = dialogs.open_files(&options).ok()?.into_iter().next()?;
        let file = picked.to_string_lossy().into_owned();
        // A text file or a missing file is not a picture
        if !is_viewable_file(fs, &file) {
            return None;
        }
        let session = Self::list_folder(fs, &file);
        let mut inner = lock(&self.inner);
        inner.sessions.get_mut(&id)?.session = session.clone();
        self.changed(&mut inner);
        Some(session)
    }

    /// The bytes of picture `index`; `None` for an unknown viewer, an index outside the list or a read failure.
    pub fn read(&self, fs: &dyn FileSystem, id: u64, index: usize) -> Option<Vec<u8>> {
        let (path, data) = {
            let inner = lock(&self.inner);
            let stored = inner.sessions.get(&id)?;
            (
                stored.session.files.get(index).cloned(),
                stored.data.as_ref().map(|d| d.1.clone()),
            )
        };
        // In-memory data has only index 0
        if let Some(bytes) = data {
            return (index == 0).then(|| bytes.to_vec());
        }
        fs.read(Path::new(&path?)).ok()
    }

    /// Forgets a viewer.
    pub fn close(&self, id: u64) {
        let mut inner = lock(&self.inner);
        inner.sessions.remove(&id);
        // The window falls back to the newest remaining viewer
        inner.current = inner.sessions.keys().next_back().copied();
        self.changed(&mut inner);
    }

    /// Records what the window drew this frame.
    pub fn publish(&self, probe: ViewerProbe) {
        *lock(&self.probe) = probe;
    }

    /// What the window drew last.
    pub fn probe(&self) -> ViewerProbe {
        *lock(&self.probe)
    }

    /// How many viewers are open.
    pub fn count(&self) -> usize {
        lock(&self.inner).sessions.len()
    }
}
