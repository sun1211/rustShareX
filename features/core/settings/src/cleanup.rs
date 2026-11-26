//! Start-up cleanup over the platform file system (flow 02 §7). The keep-count rules live in `sx-config`.
//!
//! Original: `SettingManager.CleanupFiles`, `Program.CleanTemp`. Ported from: `$TS .../settings/cleanup.ts`.

use crate::state::SettingsDeps;
use crate::store;
use std::path::Path;
use sx_config::backup::cleanup::{BackupFile, CleanupFs, CleanupSettings, cleanup};
use sx_sharex_json::Value;

/// `CleanupFs` on the platform file system; failures report false, like the trait asks.
struct PlatformCleanupFs<'a>(&'a SettingsDeps);

impl CleanupFs for PlatformCleanupFs<'_> {
    fn exists(&self, path: &str) -> bool {
        self.0.fs.stat(Path::new(path)).is_ok()
    }

    fn list(&self, dir: &str) -> Vec<BackupFile> {
        let api = store::api(self.0);
        // An unreadable folder lists nothing.
        let Ok(entries) = self.0.fs.list(Path::new(dir)) else {
            return Vec::new();
        };
        entries
            .into_iter()
            .filter(|e| !e.is_dir)
            .map(|e| {
                // The modification time orders the files; an unreadable one counts as the oldest.
                let modified = self
                    .0
                    .fs
                    .stat(Path::new(&api.join(&[dir, &e.name])))
                    .map(|s| i64::try_from(s.modified_ms).unwrap_or(0))
                    .unwrap_or(0);
                BackupFile {
                    name: e.name,
                    modified_ms: modified,
                }
            })
            .collect()
    }

    fn remove_file(&self, path: &str) -> bool {
        self.0.fs.delete(Path::new(path)).is_ok()
    }

    fn remove_dir_all(&self, path: &str) -> bool {
        remove_tree(self.0, path)
    }
}

/// Deletes a folder bottom-up (the file system trait has no recursive delete).
fn remove_tree(deps: &SettingsDeps, path: &str) -> bool {
    let api = store::api(deps);
    // A folder that cannot be listed is gone or unreadable: report the failure.
    let Ok(entries) = deps.fs.list(Path::new(path)) else {
        // Nothing was removed.
        return false;
    };
    let mut ok = true;
    // Children first; one failure makes the whole removal report false.
    for entry in entries {
        let child = api.join(&[path, &entry.name]);
        // A folder is emptied first, a file is deleted directly.
        ok &= if entry.is_dir {
            remove_tree(deps, &child)
        } else {
            deps.fs.delete(Path::new(&child)).is_ok()
        };
    }
    ok && deps.fs.delete(Path::new(path)).is_ok()
}

/// A number member, with a default.
fn number(app: &Value, key: &str, default: i64) -> i64 {
    app.as_object()
        .and_then(|o| o.get(key))
        .and_then(|v| match v {
            Value::Number(n) => n.as_i64(),
            Value::Null | Value::Bool(_) | Value::String(_) | Value::Array(_) | Value::Object(_) => None,
        })
        .unwrap_or(default)
}

/// A boolean member, with a default.
fn flag(app: &Value, key: &str, default: bool) -> bool {
    app.as_object()
        .and_then(|o| o.get(key))
        .and_then(Value::as_bool)
        .unwrap_or(default)
}

/// Runs the cleanup; returns how many files or folders were removed.
pub fn run(deps: &SettingsDeps, personal: &str, app: &Value) -> usize {
    let api = store::api(deps);
    let settings = CleanupSettings {
        cleanup_keep_file_count: number(app, "CleanupKeepFileCount", 10),
        auto_cleanup_backup_files: flag(app, "AutoCleanupBackupFiles", false),
        auto_cleanup_log_files: flag(app, "AutoCleanupLogFiles", false),
        backup_folder: store::backup_folder(deps, personal),
        logs_folder: api.join(&[personal, "Logs"]),
        temp_folder: api.join(&[personal, "Temp"]),
    };
    cleanup(&PlatformCleanupFs(deps), &api, &settings).len()
}
