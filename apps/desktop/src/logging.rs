//! Redacting log file (architect §9.1 step 1, convention §13).
//!
//! Original: `DebugHelper`. Ported from: `$TS apps/desktop/src/main/logging.ts`. Every line passes through
//! `sx_kernel::redact` before it is stored, so secrets and account names never reach the file or the memory copy.
//! Nothing is printed to the terminal.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};
use sx_kernel::redact::redact;

/// Lines kept in memory for the debug window and tests.
const KEEP: usize = 500;

/// The log: a file when a folder is given, always a bounded memory copy.
pub struct Logger {
    file: Mutex<Option<File>>,
    lines: Mutex<Vec<String>>,
}

/// Locks, ignoring poison (plain data).
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Logger {
    /// A logger writing `sharex.log` into `folder` (`None`: memory only, as `-sandbox` needs).
    pub fn new(folder: Option<&Path>) -> Self {
        // A folder that cannot be created leaves the log in memory only
        let file = folder.and_then(|dir| {
            std::fs::create_dir_all(dir).ok()?;
            OpenOptions::new()
                .create(true)
                .append(true)
                .open(dir.join("sharex.log"))
                .ok()
        });
        Self {
            file: Mutex::new(file),
            lines: Mutex::new(Vec::new()),
        }
    }

    /// Records one line (redacted, time-stamped in Unix seconds).
    pub fn info(&self, message: &str) {
        let seconds = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let line = format!("{seconds} {}", redact(message));
        // The file is best effort: a full disk must not stop the app
        if let Some(file) = lock(&self.file).as_mut() {
            let _ = writeln!(file, "{line}");
        }
        let mut lines = lock(&self.lines);
        lines.push(line);
        // Bounded: drop the oldest
        if lines.len() > KEEP {
            lines.remove(0);
        }
    }

    /// The lines kept in memory.
    pub fn lines(&self) -> Vec<String> {
        lock(&self.lines).clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_are_redacted_before_storage() {
        // A bearer token must not survive
        let log = Logger::new(None);
        log.info("upload failed: Authorization: Bearer abc123secret");
        let text = log.lines().join("\n");
        assert!(!text.contains("abc123secret"), "{text}");
    }

    #[test]
    fn memory_copy_is_bounded() {
        let log = Logger::new(None);
        // One more than the bound
        for i in 0..=KEEP {
            log.info(&format!("line {i}"));
        }
        let lines = log.lines();
        assert_eq!(lines.len(), KEEP);
        // The oldest line is the one dropped
        assert!(lines[0].ends_with("line 1"), "{}", lines[0]);
    }

    #[test]
    fn file_gets_the_line() {
        // A log folder under the temp dir, then one line
        let dir = std::env::temp_dir().join(format!("sharex-log-test-{}", std::process::id()));
        Logger::new(Some(&dir)).info("hello");
        // Read it back and clean up before asserting
        let text = std::fs::read_to_string(dir.join("sharex.log")).unwrap_or_default();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(text.contains("hello"), "{text}");
    }
}
