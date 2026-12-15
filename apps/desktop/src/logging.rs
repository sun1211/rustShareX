//! Redacting log file (architect §9.1 step 1, convention §13).
//!
//! Original: `DebugHelper`. Ported from: `$TS apps/desktop/src/main/logging.ts`. Every line passes through
//! `sx_kernel::redact` before it is stored, so secrets and account names never reach the file or the memory copy.
//! Nothing is printed to the terminal.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};
use sx_kernel::redact::redact;

/// Lines kept in memory for the debug window and tests.
const KEEP: usize = 500;

/// The log: a monthly file when a folder is given, always a bounded memory copy.
pub struct Logger {
    folder: Option<PathBuf>,
    lines: Mutex<Vec<String>>,
    /// Redacted messages the debug log window has not been given yet.
    fresh: Mutex<Vec<(u64, String)>>,
}

/// The name of the month's log file for Unix `seconds` (`ShareX-Log-yyyy-MM.txt`).
pub fn log_file_name(seconds: u64) -> String {
    let (date, _) = civil_time(seconds);
    format!("ShareX-Log-{}.txt", &date[..7])
}

/// The name of the log file the app writes to now.
pub fn current_log_name() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    log_file_name(seconds)
}

/// `(YYYY-MM-DD, HH:MM:SS)` in UTC for Unix seconds (Howard Hinnant's civil-from-days).
fn civil_time(seconds: u64) -> (String, String) {
    let days = i64::try_from(seconds / 86_400).unwrap_or(0);
    let rest = seconds % 86_400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    // Year of era, then the day of the (March-based) year
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    // March-based years: January and February belong to the next civil year
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (
        format!("{year:04}-{month:02}-{day:02}"),
        format!("{:02}:{:02}:{:02}", rest / 3600, rest % 3600 / 60, rest % 60),
    )
}

/// Locks, ignoring poison (plain data).
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Logger {
    /// A logger writing `ShareX-Log-yyyy-MM.txt` into `folder` (`None`: memory only, as `-sandbox` needs).
    pub fn new(folder: Option<&Path>) -> Self {
        Self {
            folder: folder.map(Path::to_path_buf),
            lines: Mutex::new(Vec::new()),
            fresh: Mutex::new(Vec::new()),
        }
    }

    /// Records one line (redacted): a JSON object `{level, message, time}` in the month's file (F-APP-21).
    pub fn info(&self, message: &str) {
        let seconds = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let message = redact(message);
        let line = format!("{seconds} {message}");
        // The file is best effort: a folder that cannot be made or a full disk must not stop the app
        if let Some(dir) = &self.folder {
            let (date, time) = civil_time(seconds);
            let record = serde_json::json!({
                "level": "info",
                "message": message,
                "time": format!("{date}T{time}Z"),
            });
            let _ = std::fs::create_dir_all(dir);
            let name = log_file_name(seconds);
            // A file that cannot be opened loses the line, never the app
            if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(dir.join(name)) {
                let _ = writeln!(file, "{record}");
            }
        }
        lock(&self.fresh).push((seconds, message));
        let mut lines = lock(&self.lines);
        lines.push(line);
        // Bounded: drop the oldest
        if lines.len() > KEEP {
            lines.remove(0);
        }
    }

    /// The month's log file (`None` for a memory-only logger); it exists once a line was written this month.
    pub fn current_file(&self) -> Option<PathBuf> {
        self.folder.as_ref().map(|dir| dir.join(current_log_name()))
    }

    /// The `(unix seconds, message)` pairs written since the last call, oldest first.
    pub fn take_fresh(&self) -> Vec<(u64, String)> {
        std::mem::take(&mut *lock(&self.fresh))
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
        let text: String = std::fs::read_dir(&dir)
            .map(|entries| {
                entries
                    .flatten()
                    .filter_map(|e| std::fs::read_to_string(e.path()).ok())
                    .collect()
            })
            .unwrap_or_default();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(text.contains("hello"), "{text}");
        // One JSON object per line with level, message and time
        let line: serde_json::Value =
            serde_json::from_str(text.lines().next().unwrap_or("")).unwrap_or_default();
        assert_eq!(line["level"], "info");
        assert_eq!(line["message"], "hello");
    }

    #[test]
    fn civil_time_of_known_instants() {
        // 2026-11-27 12:34:56 UTC and the epoch
        assert_eq!(
            civil_time(1_795_782_896),
            ("2026-11-27".into(), "12:34:56".into())
        );
        assert_eq!(civil_time(0), ("1970-01-01".into(), "00:00:00".into()));
        // A leap day
        assert_eq!(civil_time(1_709_164_800).0, "2024-02-29");
    }
}
