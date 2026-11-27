//! A short-lived cache of the lists behind Capture ▸ Window and Capture ▸ Monitor, so rebuilding the tray menu many
//! times does not ask the OS each time. Ported from `$TS apps/desktop/src/main/capture-targets-cache.ts`: an entry is
//! reused for 5 s (1 s for a request that needs a fresh list), callers share a read that is still running, and a
//! failed read is forgotten at once.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

/// How long a read may serve a settings rebuild.
pub const MAX_AGE_MS: u64 = 5000;
/// How long a read may serve a request that wants a fresh list (the menu opening, a start-up burst).
pub const FRESH_AGE_MS: u64 = 1000;

/// Reads the list from the OS; the error text is for the caller.
pub type Read<T> = Box<dyn Fn() -> Result<T, String> + Send + Sync>;
/// The clock in milliseconds.
pub type Now = Box<dyn Fn() -> u64 + Send + Sync>;

/// The answer of one read, filled in when it ends.
struct Cell<T> {
    answer: Mutex<Option<Result<T, String>>>,
    done: Condvar,
}

/// One read and when it started.
struct Entry<T> {
    at: u64,
    cell: Arc<Cell<T>>,
}

/// The cache of one kind of list.
pub struct TargetsCache<T> {
    read: Read<T>,
    now: Now,
    entry: Mutex<Option<Entry<T>>>,
}

/// Locks, treating a poisoned lock as usable (the data is a plain value).
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl<T: Clone> TargetsCache<T> {
    /// A cache over `read`, timed by `now`.
    pub fn new(read: Read<T>, now: Now) -> Self {
        Self {
            read,
            now,
            entry: Mutex::new(None),
        }
    }

    /// The list; `fresh` asks for a read of the last second at most, otherwise the last 5 s serve.
    pub fn get(&self, fresh: bool) -> Result<T, String> {
        // Fresh callers accept younger reads only
        let limit = if fresh { FRESH_AGE_MS } else { MAX_AGE_MS };
        let now = (self.now)();
        let (cell, mine) = {
            let mut slot = lock(&self.entry);
            // A read young enough (running or done) serves this caller too.
            match slot.as_ref() {
                Some(e) if now.saturating_sub(e.at) < limit => (Arc::clone(&e.cell), false),
                _ => {
                    let cell = Arc::new(Cell {
                        answer: Mutex::new(None),
                        done: Condvar::new(),
                    });
                    *slot = Some(Entry {
                        at: now,
                        cell: Arc::clone(&cell),
                    });
                    (cell, true)
                }
            }
        };
        // The caller that started the read runs it; the others wait for its answer.
        if mine {
            let result = (self.read)();
            // A failure is not kept: the next request reads again instead of failing for the whole window.
            // Only the entry this read created is dropped, a newer one stays.
            if result.is_err() {
                let mut slot = lock(&self.entry);
                // The slot still holds this read's cell
                if slot.as_ref().is_some_and(|e| Arc::ptr_eq(&e.cell, &cell)) {
                    *slot = None;
                }
            }
            *lock(&cell.answer) = Some(result.clone());
            cell.done.notify_all();
            // The reader answers itself
            return result;
        }
        let mut answer = lock(&cell.answer);
        // Wait until the running read has answered.
        loop {
            // The answer is there: take a copy
            if let Some(result) = answer.as_ref() {
                return result.clone();
            }
            answer = cell.done.wait(answer).unwrap_or_else(PoisonError::into_inner);
        }
    }
}
