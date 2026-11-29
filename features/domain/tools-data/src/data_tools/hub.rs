//! The state the four data tool windows read: which are open and what each was opened with. Shared between the kernel
//! commands (any thread) and the windows (UI thread); a waker repaints after a change.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The windows of this crate besides OCR.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    /// The QR code tool (S-TOOL-11).
    Qr,
    /// The hash checker (S-TOOL-20).
    Hash,
    /// The metadata viewer (S-TOOL-12).
    Metadata,
    /// The directory indexer (S-TOOL-21).
    Indexer,
}

/// One tool's window request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slot {
    /// Whether the window is wanted.
    pub open: bool,
    /// What it was opened with (text, file or folder, `scan:…`); `None` for nothing.
    pub arg: Option<String>,
    /// Counts openings so a window can tell a new request from the old one.
    pub id: u64,
}

#[derive(Default)]
struct Inner {
    slots: [Option<Slot>; 4],
    next_id: u64,
    generation: u64,
    uploads: Vec<String>,
}

/// What wakes the UI after a change.
type Waker = Arc<dyn Fn() + Send + Sync>;

/// Shared window state.
#[derive(Clone, Default)]
pub struct DataToolsHub {
    inner: Arc<Mutex<Inner>>,
    waker: Arc<Mutex<Option<Waker>>>,
}

/// Locks, treating a poisoned lock as still usable (the data is plain state).
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The index of a tool in the slot table.
fn index(tool: Tool) -> usize {
    // One fixed place per tool
    match tool {
        Tool::Qr => 0,
        Tool::Hash => 1,
        Tool::Metadata => 2,
        Tool::Indexer => 3,
    }
}

impl DataToolsHub {
    /// An empty hub.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the callback that wakes the UI after a change from another thread.
    pub fn set_waker(&self, waker: Waker) {
        *lock(&self.waker) = Some(waker);
    }

    /// Wakes the UI when it is attached.
    fn wake(&self) {
        let waker = lock(&self.waker).clone();
        // A detached hub (tests) has nobody to wake
        if let Some(wake) = waker {
            wake();
        }
    }

    /// Queues a file for the upload pipeline (a generated text or picture waiting to be started as a task).
    pub fn push_upload(&self, path: String) {
        lock(&self.inner).uploads.push(path);
    }

    /// Takes the queued files; each is started as a task by whoever runs next (command or window).
    pub fn take_uploads(&self) -> Vec<String> {
        std::mem::take(&mut lock(&self.inner).uploads)
    }

    /// How many changes happened.
    pub fn generation(&self) -> u64 {
        lock(&self.inner).generation
    }

    /// Opens (or re-opens) a tool's window with `arg`; returns the request id.
    pub fn open(&self, tool: Tool, arg: Option<String>) -> u64 {
        // The steps below run in order in `open`
        let id = {
            let mut inner = lock(&self.inner);
            inner.next_id += 1;
            let id = inner.next_id;
            inner.slots[index(tool)] = Some(Slot { open: true, arg, id });
            inner.generation += 1;
            id
        };
        self.wake();
        id
    }

    /// Closes a tool's window request.
    pub fn close(&self, tool: Tool) {
        {
            let mut inner = lock(&self.inner);
            // A window that never opened has nothing to close
            if let Some(slot) = inner.slots[index(tool)].as_mut() {
                slot.open = false;
            }
            inner.generation += 1;
        }
        self.wake();
    }

    /// The request of a tool, `None` before its first opening.
    pub fn slot(&self, tool: Tool) -> Option<Slot> {
        lock(&self.inner).slots[index(tool)].clone()
    }

    /// Whether the tool's window is wanted.
    pub fn is_open(&self, tool: Tool) -> bool {
        self.slot(tool).is_some_and(|s| s.open)
    }
}
