//! Backup naming, load candidates and cleanup rules (R2-04). Pure: the file system is injected through
//! [`CleanupFs`].

pub mod cleanup;
pub mod naming;
pub mod secrets_cipher;

pub use cleanup::{
    BACKUP_PATTERNS, BackupFile, CleanupFs, CleanupSettings, LOG_PATTERN, cleanup, matches_pattern,
    select_files_to_delete,
};
pub use naming::{
    NameClock, load_candidates, name_clock_at, newest_weekly_backup, week_of_year_first_day_monday,
    weekly_backup_name,
};
pub use secrets_cipher::{CipherError, open as open_secrets, seal as seal_secrets};
