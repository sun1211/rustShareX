//! The shared state of the system tool windows: which are open, and what they hand each other (the error line of the
//! borderless tool, the inspect target, the clipboard selection).

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The tool windows that open and close through the hub.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemTool {
    /// `BorderlessWindow` (S-TOOL-22).
    Borderless,
    /// `InspectWindow` (S-TOOL-23).
    Inspect,
    /// `ClipboardViewer` (S-TOOL-26).
    Clipboard,
    /// `MonitorTest` (S-TOOL-27).
    MonitorTest,
    /// `NetworkMonitor` (S-TOOL-28).
    Network,
}

impl SystemTool {
    /// The slot of the tool in the open list.
    fn slot(self) -> usize {
        // One slot per tool, in the order of the enum
        match self {
            Self::Borderless => 0,
            Self::Inspect => 1,
            Self::Clipboard => 2,
            Self::MonitorTest => 3,
            Self::Network => 4,
        }
    }
}

#[derive(Default)]
struct Inner {
    // Whether each window is open, and how many times it was opened (a new session restarts the window)
    open: [bool; 5],
    sessions: [u64; 5],
    // Why the last borderless toggle or top-most change failed
    error: Option<String>,
    // The window the inspect tool looks at
    target: Option<String>,
    // A pick is waiting for the user
    picking: bool,
    // Counts every change so a window knows when to read again
    revision: u64,
}

/// Locks, treating a poisoned lock as still usable (the data is plain state).
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What wakes the UI after a change from another thread.
type Waker = Arc<dyn Fn() + Send + Sync>;

/// The hub of the system tool windows; clones share one state.
#[derive(Clone, Default)]
pub struct SystemHub {
    inner: Arc<Mutex<Inner>>,
    waker: Arc<Mutex<Option<Waker>>>,
}

impl SystemHub {
    /// An empty hub.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the callback that wakes the UI.
    pub fn set_waker(&self, waker: Waker) {
        *lock(&self.waker) = Some(waker);
    }

    /// Wakes the UI when one is attached.
    pub fn wake(&self) {
        lock(&self.inner).revision += 1;
        let waker = lock(&self.waker).clone();
        // Only an attached UI has something to wake
        if let Some(wake) = waker {
            wake();
        }
    }

    /// Counts the changes so far; a window reads its data again when it moved.
    pub fn revision(&self) -> u64 {
        lock(&self.inner).revision
    }

    /// Opens or closes a window; an open starts a new session and clears the error line.
    pub fn set_open(&self, tool: SystemTool, open: bool) {
        {
            let mut inner = lock(&self.inner);
            inner.open[tool.slot()] = open;
            // Each open is a new session so an open window starts afresh
            if open {
                inner.sessions[tool.slot()] += 1;
                inner.error = None;
            }
            // A closing inspect tool forgets its target
            if !open && tool == SystemTool::Inspect {
                inner.target = None;
                inner.picking = false;
            }
        }
        self.wake();
    }

    /// Whether the window is open.
    pub fn is_open(&self, tool: SystemTool) -> bool {
        lock(&self.inner).open[tool.slot()]
    }

    /// How many times the window was opened.
    pub fn session(&self, tool: SystemTool) -> u64 {
        lock(&self.inner).sessions[tool.slot()]
    }

    /// Remembers an error line (`None` clears it).
    pub fn set_error(&self, error: Option<String>) {
        lock(&self.inner).error = error;
        self.wake();
    }

    /// The error line.
    pub fn error(&self) -> Option<String> {
        lock(&self.inner).error.clone()
    }

    /// Chooses the window the inspect tool looks at.
    pub fn set_target(&self, target: Option<String>) {
        lock(&self.inner).target = target;
        self.wake();
    }

    /// The window the inspect tool looks at.
    pub fn target(&self) -> Option<String> {
        lock(&self.inner).target.clone()
    }

    /// Marks a pick as waiting or finished.
    pub fn set_picking(&self, picking: bool) {
        lock(&self.inner).picking = picking;
        self.wake();
    }

    /// Whether a pick is waiting for the user.
    pub fn picking(&self) -> bool {
        lock(&self.inner).picking
    }
}
