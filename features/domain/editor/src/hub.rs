//! Editor sessions shared between the kernel side (jobs, the task bridge) and the window (F-ED-01, FS-14-01).
//!
//! Original: `ImageEditorForm` opened from a task, the tray or the main window. Ported from:
//! `$TS apps/desktop/src/editor-sessions.ts`. The hub is the only thing both sides touch; it holds no pixels longer than
//! a session lives.
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use sx_raster::RgbaImage;

/// What to open.
#[derive(Clone, Debug, Default)]
pub struct SessionRequest {
    /// The task waiting for the answer; `None` is a standalone editor.
    pub task: Option<u64>,
    /// The picture to start from; `None` shows the start screen (or the open dialog for the beautifier).
    pub image: Option<RgbaImage>,
    /// The file the picture came from.
    pub path: Option<String>,
    /// Open with the Background panel (the standalone beautifier).
    pub beautify: bool,
}

/// The session the window shows.
#[derive(Clone, Debug)]
pub struct ActiveSession {
    /// Session id.
    pub id: u64,
    /// The waiting task, if any.
    pub task: Option<u64>,
    /// The starting picture.
    pub image: Option<RgbaImage>,
    /// The file of the picture.
    pub path: Option<String>,
    /// The Background panel starts open.
    pub beautify: bool,
}

/// How a session ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionOutcome {
    /// The user finished: the picture to continue with.
    Finished(RgbaImage),
    /// Cancel, or the window closed.
    Cancelled,
}

/// The answer of a finished task session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskAnswer {
    /// The session.
    pub id: u64,
    /// The task that waits.
    pub task: u64,
    /// How it ended.
    pub outcome: SessionOutcome,
}

/// Everything behind the lock.
#[derive(Default)]
struct Inner {
    next_id: u64,
    queue: VecDeque<ActiveSession>,
    done: Vec<TaskAnswer>,
    opened: u32,
    finished: u32,
}

/// Callback that wakes the UI after a change.
type Waker = Arc<dyn Fn() + Send + Sync>;

/// Shared editor state; cheap to clone.
#[derive(Clone, Default)]
pub struct EditorHub {
    inner: Arc<Mutex<Inner>>,
    waker: Arc<Mutex<Option<Waker>>>,
}

/// Locks, ignoring poison.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl EditorHub {
    /// Registers the callback that repaints the window.
    pub fn set_waker(&self, waker: Waker) {
        *lock(&self.waker) = Some(waker);
    }

    /// Wakes the window.
    fn wake(&self) {
        // Cloned out of the lock so the callback never runs under it
        let waker = lock(&self.waker).clone();
        // Without a UI there is nobody to wake
        if let Some(wake) = waker {
            wake();
        }
    }

    /// Queues a session; the window opens for the first one.
    pub fn open(&self, request: SessionRequest) -> u64 {
        // Set up, act, then check the result
        let id = {
            let mut s = lock(&self.inner);
            s.next_id += 1;
            s.opened += 1;
            let id = s.next_id;
            s.queue.push_back(ActiveSession {
                id,
                task: request.task,
                image: request.image,
                path: request.path,
                beautify: request.beautify,
            });
            id
        };
        self.wake();
        id
    }

    /// True while a session is waiting for or in the window.
    pub fn wants_open(&self) -> bool {
        !lock(&self.inner).queue.is_empty()
    }

    /// The session the window shows: the oldest one.
    pub fn active(&self) -> Option<ActiveSession> {
        lock(&self.inner).queue.front().cloned()
    }

    /// Ends a session. Returns false when it already ended or never existed, so a second signal is ignored.
    pub fn finish(&self, id: u64, outcome: SessionOutcome) -> bool {
        let found = {
            let mut s = lock(&self.inner);
            // Only a queued session can finish, exactly once
            let Some(position) = s.queue.iter().position(|q| q.id == id) else {
                return false;
            };
            let session = s.queue.remove(position);
            s.finished += 1;
            // A task keeps its answer for the bridge; a standalone editor has nobody to tell
            if let Some(task) = session.and_then(|q| q.task) {
                s.done.push(TaskAnswer { id, task, outcome });
            }
            true
        };
        self.wake();
        found
    }

    /// Takes the answer of one session once.
    pub fn take_result(&self, id: u64) -> Option<SessionOutcome> {
        let mut s = lock(&self.inner);
        let position = s.done.iter().position(|a| a.id == id)?;
        Some(s.done.remove(position).outcome)
    }

    /// Takes every answer, oldest first.
    pub fn drain_results(&self) -> Vec<TaskAnswer> {
        std::mem::take(&mut lock(&self.inner).done)
    }

    /// `(opened, finished)` session counts for `state.inspect`.
    pub fn counts(&self) -> (u32, u32) {
        let s = lock(&self.inner);
        (s.opened, s.finished)
    }
}
