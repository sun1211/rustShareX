//! Moving the old `History.json` and `History.xml` into the database. Original: `HistoryManager` migration at start.
//! Ported from: `$TS packages/core/src/features/history/history-migration.ts` (`migrateLegacyHistory`).

use std::path::{Path, PathBuf};
use sx_history_format::{parse_history_json, parse_history_xml};
use sx_platform::error::PlatformResult;
use sx_platform::fs::FileSystem;
use sx_platform::history_db::{HistoryDb, HistoryItem};

/// The legacy files in the order they are tried.
const LEGACY_FILES: [&str; 2] = ["History.json", "History.xml"];

/// A legacy item as a database row.
fn convert(item: &sx_history_format::HistoryItem) -> HistoryItem {
    HistoryItem {
        file_name: item.file_name.clone().unwrap_or_default(),
        file_path: item.file_path.clone().unwrap_or_default(),
        date_time: item.date_time.clone().unwrap_or_default(),
        item_type: item.item_type.clone().unwrap_or_default(),
        host: item.host.clone().unwrap_or_default(),
        url: item.url.clone().unwrap_or_default(),
        thumbnail_url: item.thumbnail_url.clone().unwrap_or_default(),
        deletion_url: item.deletion_url.clone().unwrap_or_default(),
        short_url: item.shortened_url.clone().unwrap_or_default(),
        tags: item
            .tags
            .as_ref()
            .map(|t| {
                t.iter()
                    .map(|(k, v)| (k.to_owned(), v.map(str::to_owned)))
                    .collect()
            })
            .unwrap_or_default(),
    }
}

/// A name in `backup` that is not taken: `History.json`, then `History.1.json`, `History.2.json`…
fn free_name(fs: &dyn FileSystem, backup: &Path, name: &str) -> PathBuf {
    let first = backup.join(name);
    // The plain name is free.
    if fs.stat(&first).is_err() {
        return first;
    }
    let (stem, ext) = name.rsplit_once('.').unwrap_or((name, ""));
    // Try numbered names until one is free; a bound keeps a full folder from looping forever.
    for n in 1..1000 {
        let candidate = backup.join(format!("{stem}.{n}.{ext}"));
        // The first free numbered name wins.
        if fs.stat(&candidate).is_err() {
            // Free: use it.
            return candidate;
        }
    }
    first
}

/// Imports the legacy files of `folder` (unless the database already existed) and sets them aside in `backup`.
/// A file that cannot be read or parsed stays where it is. Returns the rows imported.
pub fn migrate(
    fs: &dyn FileSystem,
    db: &dyn HistoryDb,
    folder: &Path,
    backup: &Path,
    database_existed: bool,
) -> PlatformResult<usize> {
    let mut imported = 0;
    // Each legacy file on its own: JSON first, then XML.
    for name in LEGACY_FILES {
        let path = folder.join(name);
        // No such legacy file: nothing to do for it.
        let Ok(bytes) = fs.read(&path) else {
            continue;
        };
        // A file that is not UTF-8 text stays.
        let Ok(text) = String::from_utf8(bytes) else {
            continue;
        };
        // The extension picks the parser.
        let parsed = if name.ends_with(".json") {
            parse_history_json(&text)
        } else {
            parse_history_xml(&text)
        };
        // A file that does not parse, or has text but no items, stays so nothing is lost.
        let items = match parsed {
            Ok(items) if !(items.is_empty() && !text.trim().is_empty()) => items,
            Ok(_) | Err(_) => continue,
        };
        // An existing database keeps its rows; the old file is only set aside.
        if !database_existed {
            let rows: Vec<HistoryItem> = items.iter().map(convert).collect();
            db.import_legacy(&rows)?;
            imported += rows.len();
        }
        // Move the file to the backup folder under a free name.
        fs.create_dir_all(backup)?;
        let target = free_name(fs, backup, name);
        fs.rename(&path, &target)?;
    }
    Ok(imported)
}
