//! Watch folder rules: the duplicate-event window and the "file is ready" check.
//!
//! Original: `WatchFolder.cs` (`WatchFolderDuplicateEventTimer`, the `WaitWhileAsync` loop of `fileWatcher_Created`).
//! Ported from: `$TS packages/core/src/features/watch-folders/watch.ts`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// The same path inside this window is one event (`WatchFolderDuplicateEventTimer.expireTime`).
pub const DUPLICATE_EVENT_MS: u64 = 1000;
/// Wait before the first size read (`WaitWhileAsync` start delay).
pub const READY_START_DELAY_MS: u64 = 1000;
/// Time between size reads.
pub const READY_INTERVAL_MS: u64 = 250;
/// Checking stops this long after the first read.
pub const READY_TIMEOUT_MS: u64 = 5000;
/// Reads of the same non-zero size that make a file ready (`successCount < 4`).
pub const READY_STABLE_READS: u32 = 4;

/// Remembers when each path was last seen so repeated OS events for one file count once.
#[derive(Debug, Default)]
pub struct DuplicateFilter {
    seen: HashMap<PathBuf, u64>,
}

impl DuplicateFilter {
    /// True when `path` was seen less than a window ago (and restarts the window); false for a fresh event, which is
    /// remembered.
    pub fn is_duplicate(&mut self, path: &Path, now_ms: u64) -> bool {
        // Elapsed entries go first (`CleanElapsedTimers`)
        self.seen
            .retain(|_, started| now_ms.saturating_sub(*started) < DUPLICATE_EVENT_MS);
        // A path still inside its window is a duplicate; either way the window restarts now
        let duplicate = self.seen.contains_key(path);
        self.seen.insert(path.to_path_buf(), now_ms);
        duplicate
    }
}

/// What the readiness check needs from the outside, so tests can drive time.
pub trait Readiness {
    /// Milliseconds on a monotonic clock.
    fn now_ms(&self) -> u64;
    /// Waits `ms` milliseconds.
    fn delay(&self, ms: u64);
    /// Whether another program still has the file open for writing (Windows sharing violations).
    fn is_locked(&self, path: &Path) -> bool;
    /// The current size in bytes; 0 when the file cannot be read.
    fn size_of(&self, path: &Path) -> u64;
    /// True when the check should stop early (the watches were replaced).
    fn cancelled(&self) -> bool {
        false
    }
}

/// Waits one second, then checks every 250 ms: an unlocked file whose non-zero size equals the previous read is one
/// stable read, four make it ready. A locked file forgets the previous size. Five seconds after the first check the
/// file is given up (false).
pub fn wait_until_ready(path: &Path, ready: &dyn Readiness) -> bool {
    let mut stable = 0;
    // -1 = no previous read (an empty file reads 0, which must not match)
    let mut previous: i128 = -1;
    ready.delay(READY_START_DELAY_MS);
    let started = ready.now_ms();
    // Poll until the size is stable and the file is unlocked, or the time runs out
    loop {
        // A replaced watch ends the wait without an answer
        if ready.cancelled() {
            return false;
        }
        // One check of the original's callback
        if ready.is_locked(path) {
            // A locked file is still being written
            previous = -1;
        } else {
            let size = i128::from(ready.size_of(path));
            // The same non-zero size as the last read is one more stable read
            if size > 0 && size == previous {
                stable += 1;
            }
            previous = size;
        }
        // Enough stable reads: the file is ready
        if stable >= READY_STABLE_READS {
            return true;
        }
        // The timeout counts from the first check
        if ready.now_ms().saturating_sub(started) >= READY_TIMEOUT_MS {
            return false;
        }
        ready.delay(READY_INTERVAL_MS);
    }
}
