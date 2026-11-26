//! Which backup and log files an automatic cleanup deletes.
//!
//! Original: `SettingManager.CleanupFiles`, `Program.CleanTemp`. Ported from: `$TS .../settings/cleanup.ts`,
//! `backup-policy.ts`.
use crate::paths::PathApi;

/// The backup file patterns (one per settings file and the history).
pub const BACKUP_PATTERNS: [&str; 4] = [
    "ApplicationConfig-*.json",
    "HotkeysConfig-*.json",
    "UploadersConfig-*.json",
    "History-*.json",
];

/// The log file pattern.
pub const LOG_PATTERN: &str = "ShareX-Log-*.txt";

/// A file with its modification time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackupFile {
    /// The file name (no folder).
    pub name: String,
    /// The last modification, milliseconds since the epoch.
    pub modified_ms: i64,
}

/// The file system cleanup uses; failures report false and are never raised.
pub trait CleanupFs {
    /// Whether a folder exists.
    fn exists(&self, path: &str) -> bool;
    /// The files directly in a folder.
    fn list(&self, dir: &str) -> Vec<BackupFile>;
    /// Deletes a file.
    fn remove_file(&self, path: &str) -> bool;
    /// Deletes a folder with everything in it.
    fn remove_dir_all(&self, path: &str) -> bool;
}

/// What cleanup needs to know.
#[derive(Clone, Debug)]
pub struct CleanupSettings {
    /// How many newest files to keep (negative counts as 0).
    pub cleanup_keep_file_count: i64,
    /// Clean the backup folder.
    pub auto_cleanup_backup_files: bool,
    /// Clean the log folder.
    pub auto_cleanup_log_files: bool,
    /// The backup folder.
    pub backup_folder: String,
    /// The log folder.
    pub logs_folder: String,
    /// The temp folder (always removed when present).
    pub temp_folder: String,
}

/// A case-insensitive glob match with `*` (any run) and `?` (one character).
pub fn matches_pattern(name: &str, pattern: &str) -> bool {
    let name: Vec<char> = name.to_lowercase().chars().collect();
    let pattern: Vec<char> = pattern.to_lowercase().chars().collect();
    let (mut n, mut p) = (0, 0);
    // Where the last `*` was and which name position it currently absorbs up to
    let mut star: Option<(usize, usize)> = None;
    // Walk the name, backtracking to the last star on a mismatch
    while n < name.len() {
        // A literal or `?` consumes one character
        if p < pattern.len() && (pattern[p] == '?' || pattern[p] == name[n]) {
            n += 1;
            p += 1;
        } else if p < pattern.len() && pattern[p] == '*' {
            // A star starts by matching nothing
            star = Some((p, n));
            p += 1;
        } else if let Some((star_p, star_n)) = star {
            // Let the star absorb one more character
            p = star_p + 1;
            n = star_n + 1;
            star = Some((star_p, star_n + 1));
        } else {
            // A mismatch with no star to retry
            return false;
        }
    }
    // Only trailing stars may remain in the pattern
    pattern[p..].iter().all(|c| *c == '*')
}

/// The names to delete: files matching the pattern, newest first, without the `keep` newest.
pub fn select_files_to_delete(files: &[BackupFile], pattern: &str, keep: i64) -> Vec<String> {
    let mut matching: Vec<&BackupFile> = files
        .iter()
        .filter(|file| matches_pattern(&file.name, pattern))
        .collect();
    // Newest first
    matching.sort_by_key(|file| std::cmp::Reverse(file.modified_ms));
    // A negative keep count keeps nothing
    let keep = usize::try_from(keep.max(0)).unwrap_or(0);
    matching
        .into_iter()
        .skip(keep)
        .map(|file| file.name.clone())
        .collect()
}

/// Deletes the files of a folder that a pattern selects; returns the paths that were deleted.
fn clean_folder(
    fs: &dyn CleanupFs,
    api: &PathApi,
    folder: &str,
    patterns: &[&str],
    keep: i64,
    deleted: &mut Vec<String>,
) {
    let files = fs.list(folder);
    // One pass per pattern
    for pattern in patterns {
        // Each selected file is deleted; a failure only skips that file
        for name in select_files_to_delete(&files, pattern, keep) {
            let path = api.join(&[folder, &name]);
            // Only a deleted file is reported
            if fs.remove_file(&path) {
                deleted.push(path);
            }
        }
    }
}

/// Runs the automatic cleanup and returns every path that was deleted (the temp folder first).
pub fn cleanup(fs: &dyn CleanupFs, api: &PathApi, settings: &CleanupSettings) -> Vec<String> {
    let mut deleted = Vec::new();
    // The temp folder is always removed
    if fs.exists(&settings.temp_folder) && fs.remove_dir_all(&settings.temp_folder) {
        deleted.push(settings.temp_folder.clone());
    }
    // Backups are cleaned only when switched on
    if settings.auto_cleanup_backup_files {
        clean_folder(
            fs,
            api,
            &settings.backup_folder,
            &BACKUP_PATTERNS,
            settings.cleanup_keep_file_count,
            &mut deleted,
        );
    }
    // Same for logs
    if settings.auto_cleanup_log_files {
        clean_folder(
            fs,
            api,
            &settings.logs_folder,
            &[LOG_PATTERN],
            settings.cleanup_keep_file_count,
            &mut deleted,
        );
    }
    deleted
}
