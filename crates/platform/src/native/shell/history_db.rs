//! `HistoryDb` on SQLite with the original `History` table (ADR 0011), so a database made by ShareX opens as is.
//!
//! Original: `HistoryManagerSQLite` (`ShareX.HistoryLib`). Ported from: `$TS packages/node/src/sqlite-history-store.ts`.
//! The schema is the `HISTORY_TABLE_SQL` of `libs/history-format` (a platform crate may not depend on a library of its
//! own layer, so the text is repeated here and a test compares the columns). The journal mode is left at the default
//! (WAL off, as the original) and `busy_timeout` is 5 s because the original app may hold the file briefly.

use crate::error::{PlatformError, PlatformResult};
use crate::history_db::{HistoryDb, HistoryFilter, HistoryItem, HistoryRecord, apply_filter};
use rusqlite::{Connection, OptionalExtension, Row, params};
use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

/// The original table definition (same text as `sx_history_format::HISTORY_TABLE_SQL`).
pub const HISTORY_TABLE_SQL: &str = "CREATE TABLE IF NOT EXISTS History (
    Id INTEGER PRIMARY KEY AUTOINCREMENT,
    FileName TEXT,
    FilePath TEXT,
    DateTime TEXT,
    Type TEXT,
    Host TEXT,
    URL TEXT,
    ThumbnailURL TEXT,
    DeletionURL TEXT,
    ShortenedURL TEXT,
    Tags TEXT
);";

const INSERT: &str = "INSERT INTO History (FileName, FilePath, DateTime, Type, Host, URL, ThumbnailURL, DeletionURL, \
                      ShortenedURL, Tags) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)";
const SELECT: &str = "SELECT Id, FileName, FilePath, DateTime, Type, Host, URL, ThumbnailURL, DeletionURL, ShortenedURL, \
                      Tags FROM History";

/// The history database file.
pub struct NativeHistoryDb {
    conn: Mutex<Connection>,
}

/// A database error as a platform error (the SQLite message names the problem, never row content).
fn db_error(error: &rusqlite::Error) -> PlatformError {
    PlatformError::Io(format!("history database: {error}"))
}

/// An empty text is stored as NULL, as the original writer does.
fn cell(text: &str) -> Option<&str> {
    // Empty and absent are the same in the table
    if text.is_empty() { None } else { Some(text) }
}

/// A JSON string literal (the escaping of `JSON.stringify`).
fn json_string(value: &str) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "\"\"".to_owned())
}

/// The `Tags` cell: a compact JSON object in tag order, valueless tags as `null`; no tags is NULL.
fn tags_cell(tags: &BTreeMap<String, Option<String>>) -> Option<String> {
    // No tags: NULL
    if tags.is_empty() {
        return None;
    }
    let members: Vec<String> = tags
        .iter()
        .map(|(key, value)| {
            let value = value.as_deref().map_or_else(|| "null".to_owned(), json_string);
            format!("{}:{value}", json_string(key))
        })
        .collect();
    Some(format!("{{{}}}", members.join(",")))
}

/// Reads the `Tags` cell; a corrupt or non-object cell loses the tags but not the row.
fn tags_from_cell(cell: Option<&str>) -> BTreeMap<String, Option<String>> {
    // NULL and empty cells have no tags
    let Some(text) = cell.filter(|t| !t.is_empty()) else {
        return BTreeMap::new();
    };
    // Corrupt JSON or anything but an object loses the tags
    let Ok(serde_json::Value::Object(object)) = serde_json::from_str::<serde_json::Value>(text) else {
        // No tags, the row is kept
        return BTreeMap::new();
    };
    // Null (Favorite) and non-string values read as valueless tags
    object
        .into_iter()
        .map(|(key, value)| (key, value.as_str().map(str::to_owned)))
        .collect()
}

/// One row as a record; NULL columns read as empty.
fn record_of(row: &Row<'_>) -> rusqlite::Result<HistoryRecord> {
    let text =
        |i: usize| -> rusqlite::Result<String> { Ok(row.get::<_, Option<String>>(i)?.unwrap_or_default()) };
    Ok(HistoryRecord {
        id: row.get(0)?,
        item: HistoryItem {
            file_name: text(1)?,
            file_path: text(2)?,
            date_time: text(3)?,
            item_type: text(4)?,
            host: text(5)?,
            url: text(6)?,
            thumbnail_url: text(7)?,
            deletion_url: text(8)?,
            short_url: text(9)?,
            tags: tags_from_cell(row.get::<_, Option<String>>(10)?.as_deref()),
        },
    })
}

/// The ten column values of an insert, in column order.
fn values(item: &HistoryItem) -> [Option<String>; 10] {
    let own = |s: &str| cell(s).map(str::to_owned);
    [
        own(&item.file_name),
        own(&item.file_path),
        own(&item.date_time),
        own(&item.item_type),
        own(&item.host),
        own(&item.url),
        own(&item.thumbnail_url),
        own(&item.deletion_url),
        own(&item.short_url),
        tags_cell(&item.tags),
    ]
}

impl NativeHistoryDb {
    /// Opens (creating when needed) the database at `path`, with its folder.
    pub fn open(path: &Path) -> PlatformResult<Self> {
        // The folder of the file may not exist yet
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent).map_err(|e| super::io_error(&e, "history folder"))?;
        }
        let conn = Connection::open(path).map_err(|e| db_error(&e))?;
        // Another instance (the original app) may hold the file for a moment
        conn.busy_timeout(std::time::Duration::from_secs(5))
            .map_err(|e| db_error(&e))?;
        conn.execute_batch(HISTORY_TABLE_SQL).map_err(|e| db_error(&e))?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    /// A private in-memory database (tests of the mapping without a file).
    pub fn open_in_memory() -> PlatformResult<Self> {
        let conn = Connection::open_in_memory().map_err(|e| db_error(&e))?;
        conn.execute_batch(HISTORY_TABLE_SQL).map_err(|e| db_error(&e))?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn conn(&self) -> MutexGuard<'_, Connection> {
        // A panic in another thread cannot leave the connection half-used: SQLite rolls its own transaction back
        self.conn
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl HistoryDb for NativeHistoryDb {
    fn add(&self, item: &HistoryItem) -> PlatformResult<i64> {
        let conn = self.conn();
        conn.execute(INSERT, rusqlite::params_from_iter(values(item)))
            .map_err(|e| db_error(&e))?;
        Ok(conn.last_insert_rowid())
    }

    fn query(&self, filter: &HistoryFilter) -> PlatformResult<Vec<HistoryRecord>> {
        let conn = self.conn();
        // Newest first (highest id), then the shared filter rules and the cap
        let mut statement = conn
            .prepare(&format!("{SELECT} ORDER BY Id DESC"))
            .map_err(|e| db_error(&e))?;
        let rows = statement
            .query_map([], record_of)
            .and_then(|mapped| mapped.collect::<rusqlite::Result<Vec<_>>>())
            .map_err(|e| db_error(&e))?;
        Ok(apply_filter(rows, filter))
    }

    fn by_ids(&self, ids: &[i64]) -> PlatformResult<Vec<HistoryRecord>> {
        let conn = self.conn();
        let mut statement = conn
            .prepare(&format!("{SELECT} WHERE Id = ?1"))
            .map_err(|e| db_error(&e))?;
        let mut found = Vec::new();
        // One lookup per id keeps the statement fixed; the order of `ids` is kept and unknown ids are skipped
        for id in ids {
            let row = statement
                .query_row(params![id], record_of)
                .optional()
                .map_err(|e| db_error(&e))?;
            found.extend(row);
        }
        Ok(found)
    }

    fn update(&self, record: &HistoryRecord) -> PlatformResult<()> {
        use rusqlite::types::Value;
        let conn = self.conn();
        // NULL for an absent cell, the id as a real integer last
        let mut bound: Vec<Value> = values(&record.item)
            .into_iter()
            .map(|c| c.map_or(Value::Null, Value::Text))
            .collect();
        bound.push(Value::Integer(record.id));
        let changed = conn
            .execute(
                "UPDATE History SET FileName = ?1, FilePath = ?2, DateTime = ?3, Type = ?4, Host = ?5, URL = ?6, \
                 ThumbnailURL = ?7, DeletionURL = ?8, ShortenedURL = ?9, Tags = ?10 WHERE Id = ?11",
                rusqlite::params_from_iter(bound),
            )
            .map_err(|e| db_error(&e))?;
        // Updating a row that does not exist is an error
        if changed == 0 {
            return Err(PlatformError::NotFound(format!("history row {}", record.id)));
        }
        Ok(())
    }

    fn delete(&self, ids: &[i64]) -> PlatformResult<()> {
        let mut conn = self.conn();
        // All deletes of one call are one transaction
        let tx = conn.transaction().map_err(|e| db_error(&e))?;
        // One delete per id; an unknown id deletes nothing and is not an error
        for id in ids {
            tx.execute("DELETE FROM History WHERE Id = ?1", params![id])
                .map_err(|e| db_error(&e))?;
        }
        tx.commit().map_err(|e| db_error(&e))
    }

    fn import_legacy(&self, items: &[HistoryItem]) -> PlatformResult<()> {
        let mut conn = self.conn();
        let tx = conn.transaction().map_err(|e| db_error(&e))?;
        // Rows already stored count by path, URL and time (the key of the contract)
        let mut seen: HashSet<(String, String, String)> = {
            let mut statement = tx
                .prepare("SELECT FilePath, URL, DateTime FROM History")
                .map_err(|e| db_error(&e))?;
            statement
                .query_map([], |r| {
                    let text = |i: usize| -> rusqlite::Result<String> {
                        Ok(r.get::<_, Option<String>>(i)?.unwrap_or_default())
                    };
                    Ok((text(0)?, text(1)?, text(2)?))
                })
                .and_then(|mapped| mapped.collect::<rusqlite::Result<HashSet<_>>>())
                .map_err(|e| db_error(&e))?
        };
        // Batch order is kept; a duplicate (of the table or of the batch itself) is skipped
        for item in items {
            let key = (item.file_path.clone(), item.url.clone(), item.date_time.clone());
            // `insert` is false when the key was already there
            if !seen.insert(key) {
                continue;
            }
            tx.execute(INSERT, rusqlite::params_from_iter(values(item)))
                .map_err(|e| db_error(&e))?;
        }
        tx.commit().map_err(|e| db_error(&e))
    }
}
