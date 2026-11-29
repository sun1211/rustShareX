//! The state the OCR windows read: the session picture, the recognition progress and the pack downloads.
//! Shared between the kernel commands (any thread) and the windows (UI thread); a waker repaints after a change.

use super::io::PackOutcome;
use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

/// The picture the OCR window works on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OcrSession {
    /// The picture as PNG; `None` when the window opened without one.
    pub png: Option<Arc<Vec<u8>>>,
    /// The file the picture came from, so the text can be saved beside it.
    pub source: Option<String>,
    /// Counts sessions so a window can tell a new picture from the old one.
    pub id: u64,
}

/// One running pack download that later clicks join.
struct Download {
    outcome: Mutex<Option<PackOutcome>>,
    done: Condvar,
}

#[derive(Default)]
struct Inner {
    session: Option<OcrSession>,
    next_id: u64,
    progress: Option<(u64, u64)>,
    packs_open: bool,
    pack_progress: HashMap<String, (u64, u64)>,
    downloads: HashMap<String, Arc<Download>>,
    generation: u64,
}

/// Locks, treating a poisoned lock as still usable (the data is plain state).
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// What a caller of [`OcrHub::begin_download`] has to do.
pub enum DownloadTicket {
    /// Nobody downloads this pack: do it, then call [`OcrHub::finish_download`].
    Run,
    /// Another download of the pack runs: wait for it.
    Join(Joined),
}

/// A running download a later click waits for.
pub struct Joined(Arc<Download>);

impl Joined {
    /// Blocks until the downloader stores the outcome.
    pub fn wait(&self) -> PackOutcome {
        let mut outcome = lock(&self.0.outcome);
        // Waits for the downloader to store the outcome
        loop {
            // The outcome is stored once and then kept
            if let Some(done) = outcome.clone() {
                return done;
            }
            outcome = self
                .0
                .done
                .wait(outcome)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
    }
}

/// What wakes the UI after a change.
type Waker = Arc<dyn Fn() + Send + Sync>;

/// Shared OCR state.
#[derive(Clone, Default)]
pub struct OcrHub {
    inner: Arc<Mutex<Inner>>,
    waker: Arc<Mutex<Option<Waker>>>,
}

impl OcrHub {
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

    /// Opens a new session on `png`.
    pub fn open(&self, png: Option<Vec<u8>>, source: Option<String>) -> u64 {
        // A new session gets the next id so a late result of an older one is recognizable
        let mut inner = lock(&self.inner);
        inner.next_id += 1;
        let id = inner.next_id;
        inner.session = Some(OcrSession {
            png: png.map(Arc::new),
            source,
            id,
        });
        inner.progress = None;
        self.changed(&mut inner);
        id
    }

    /// The open session.
    pub fn session(&self) -> Option<OcrSession> {
        lock(&self.inner).session.clone()
    }

    /// Replaces the picture of the open session; `source` is where it came from.
    pub fn replace_picture(&self, png: Vec<u8>, source: Option<String>) {
        let mut inner = lock(&self.inner);
        // Without a session there is nothing to replace
        if let Some(session) = inner.session.as_mut() {
            session.png = Some(Arc::new(png));
            session.source = source;
        }
        self.changed(&mut inner);
    }

    /// Forgets the session (the window closed).
    pub fn close(&self) -> Option<OcrSession> {
        // Taking the session ends it; the progress of its run goes with it
        let mut inner = lock(&self.inner);
        let session = inner.session.take();
        inner.progress = None;
        self.changed(&mut inner);
        session
    }

    /// Records the recognition progress (`None` when it ended).
    pub fn set_progress(&self, progress: Option<(u64, u64)>) {
        let mut inner = lock(&self.inner);
        inner.progress = progress;
        self.changed(&mut inner);
    }

    /// The recognition progress as (received, total).
    pub fn progress(&self) -> Option<(u64, u64)> {
        lock(&self.inner).progress
    }

    /// Opens or closes the pack manager.
    pub fn set_packs_open(&self, open: bool) {
        let mut inner = lock(&self.inner);
        inner.packs_open = open;
        self.changed(&mut inner);
    }

    /// Whether the pack manager is wanted.
    pub fn packs_open(&self) -> bool {
        lock(&self.inner).packs_open
    }

    /// The progress of a pack download as (received, total).
    pub fn pack_progress(&self, code: &str) -> Option<(u64, u64)> {
        lock(&self.inner).pack_progress.get(code).copied()
    }

    /// Records the progress of a pack download.
    pub fn set_pack_progress(&self, code: &str, received: u64, total: u64) {
        let mut inner = lock(&self.inner);
        inner.pack_progress.insert(code.to_owned(), (received, total));
        self.changed(&mut inner);
    }

    /// Starts a download of `code`, or tells the caller to join the one that runs.
    pub fn begin_download(&self, code: &str) -> DownloadTicket {
        let mut inner = lock(&self.inner);
        // The same pack is never downloaded twice at once
        if let Some(running) = inner.downloads.get(code) {
            return DownloadTicket::Join(Joined(Arc::clone(running)));
        }
        inner.downloads.insert(
            code.to_owned(),
            Arc::new(Download {
                outcome: Mutex::new(None),
                done: Condvar::new(),
            }),
        );
        DownloadTicket::Run
    }

    /// Ends the download of `code` with `outcome` and releases the joiners.
    pub fn finish_download(&self, code: &str, outcome: PackOutcome) {
        let mut inner = lock(&self.inner);
        inner.pack_progress.remove(code);
        // The entry goes away so a later click downloads again
        if let Some(download) = inner.downloads.remove(code) {
            *lock(&download.outcome) = Some(outcome);
            download.done.notify_all();
        }
        self.changed(&mut inner);
    }

    /// Whether a download of `code` runs.
    pub fn is_downloading(&self, code: &str) -> bool {
        lock(&self.inner).downloads.contains_key(code)
    }
}
