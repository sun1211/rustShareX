//! `sharex history list` and `sharex history search <text>` (F-HIST): the rows of the desktop app's `History.db` in
//! the personal folder, newest first.
//!
//! Ported from: `$TS` `apps/cli/src/commands/history.ts`. The database is the platform's own `HistoryDb`.

use crate::usage::{CliError, CliResult, Flag, parse, print_json, print_line};
use crate::{EXIT_OK, Env, personal_folder};
use serde_json::json;
use std::collections::HashSet;
use std::io::Write;
use sx_platform::fs::FileSystem;
use sx_platform::history_db::{HistoryDb, HistoryFilter, HistoryRecord};
use sx_platform::native::shell::files::NativeFileSystem;
use sx_platform::native::shell::history_db::NativeHistoryDb;
use sx_platform::native::shell::paths::NativePaths;

/// The usage of `history`.
pub(crate) const USAGE: &str = "Usage:\n  sharex history list [--limit N] [--type Image|Text|File|URL] [--favorites] [--json]\n  sharex history search <text> [--limit N] [--json]\n\nReads History.db in the personal folder (SHAREX_PERSONAL_FOLDER), newest first.";

/// The flags of `history`.
const FLAGS: [Flag; 3] = [
    Flag::value("limit", None),
    Flag::value("type", None),
    Flag::switch("favorites"),
];

/// Original: the history window shows the newest 100 rows by default.
const DEFAULT_LIMIT: usize = 100;

/// A limit as `Number.parseInt(text, 10)` reads it, accepted only when it is a whole number above zero.
fn parse_limit(text: &str) -> Option<usize> {
    // A sign, then the leading digits; whatever follows the digits is ignored
    let trimmed = text.trim_start();
    let digits: String = trimmed
        .strip_prefix('+')
        .unwrap_or(trimmed)
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    // A negative number or no digits at all is not a limit; an enormous one means "everything"
    if trimmed.starts_with('-') || digits.is_empty() {
        return None;
    }
    let limit = digits.parse::<usize>().unwrap_or(usize::MAX);
    (limit >= 1).then_some(limit)
}

/// One row as plain values for JSON and text output (`$TS` `describe`).
fn describe(record: &HistoryRecord) -> serde_json::Value {
    json!({
        "id": record.id,
        "dateTime": record.item.date_time,
        "type": record.item.item_type,
        "fileName": record.item.file_name,
        "url": record.item.url,
        "host": record.item.host,
        "filePath": record.item.file_path,
    })
}

/// Runs `sharex history`.
pub(crate) fn run(args: &[String], env: Env, out: &mut dyn Write) -> CliResult {
    let (action, rest) = args.split_first().map_or(("", &[][..]), |(a, r)| (a.as_str(), r));
    let flags = parse(rest, &FLAGS)?;
    // list and search are the two actions
    if !matches!(action, "list" | "search") {
        return Err(CliError::usage("Use `history list` or `history search <text>`."));
    }
    let text = flags.positionals.first();
    // A search needs something to look for
    if action == "search" && text.is_none() {
        return Err(CliError::usage("`history search` needs the text to look for."));
    }
    // The limit must be a positive whole number
    let limit = match flags.value("limit") {
        Some(given) => {
            parse_limit(given).ok_or_else(|| CliError::usage("--limit must be a whole number above zero."))?
        }
        None => DEFAULT_LIMIT,
    };
    let path = personal_folder(env, &NativePaths::detect()).join("History.db");
    // No database yet means no history (opening would create an empty one, which a read-only command must not do)
    if NativeFileSystem.stat(&path).is_err() {
        return Err(CliError::not_found(format!(
            "There is no history yet. Expected the database at {}",
            path.display()
        )));
    }
    let db = NativeHistoryDb::open(&path).map_err(|e| CliError::failed(e.to_string()))?;
    let type_filter = flags.value("type");
    let common = HistoryFilter {
        max_item_count: limit,
        filter_type: type_filter.is_some(),
        item_type: type_filter.unwrap_or_default().to_owned(),
        filter_favorites: flags.has("favorites"),
        ..HistoryFilter::default()
    };
    let query = |filter: &HistoryFilter| db.query(filter).map_err(|e| CliError::failed(e.to_string()));
    // A list is one query; a search starts with the name query and adds the URL query below
    let mut records = match (action, text) {
        // A search matches the name (or a tag value) in one query ...
        ("search", Some(text)) => query(&HistoryFilter {
            filename: format!("*{text}*"),
            search_in_tags: true,
            ..common.clone()
        })?,
        _ => query(&common)?,
    };
    // The filters are ANDed, so the URL is a second query; the rows merge once each, newest first
    if let (true, Some(text)) = (action == "search", text) {
        let by_url = query(&HistoryFilter {
            url: text.clone(),
            ..common
        })?;
        let seen: HashSet<i64> = records.iter().map(|r| r.id).collect();
        records.extend(by_url.into_iter().filter(|r| !seen.contains(&r.id)));
        records.sort_by_key(|r| std::cmp::Reverse(r.id));
        records.truncate(limit);
    }
    // JSON prints the array; text prints tab-separated columns
    if flags.json() {
        print_json(
            out,
            &serde_json::Value::Array(records.iter().map(describe).collect()),
        );
    } else {
        // One line per row: date, type, file name, URL
        for record in &records {
            let item = &record.item;
            let columns = [&item.date_time, &item.item_type, &item.file_name, &item.url];
            print_line(out, &columns.map(String::as_str).join("\t"));
        }
    }
    Ok(EXIT_OK)
}
