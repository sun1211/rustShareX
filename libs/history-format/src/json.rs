//! `History.json`: comma-separated JSON objects with no enclosing brackets.
//!
//! Original: `HistoryManagerJSON` (wraps the file in `[` … `]` before deserializing, appends `,\r\n{…}` per item).
//! Ported from: `$TS packages/core/src/formats/history/json.ts`.

use sx_sharex_json::{Eol, Object, Value, WriteOptions, read_json, write_json};

use crate::error::HistoryError;
use crate::item::{HistoryItem, Tags, non_empty};

/// A non-empty string member, or `None` (the original never stores empty strings; other JSON types are ignored).
fn text(object: &Object, key: &str) -> Option<String> {
    non_empty(object.get(key).and_then(Value::as_str))
}

/// One history item from its JSON object.
fn item_from_object(object: &Object) -> HistoryItem {
    // Tags are read key by key; a null (or non-string) value is meaningful: the valueless "Favorite" tag
    let tags = object.get("Tags").and_then(Value::as_object).map(|tags| {
        tags.iter()
            .map(|(key, value)| (key.to_owned(), value.as_str().map(str::to_owned)))
            .collect::<Tags>()
    });
    HistoryItem {
        file_name: text(object, "FileName"),
        file_path: text(object, "FilePath"),
        date_time: text(object, "DateTime"),
        item_type: text(object, "Type"),
        host: text(object, "Host"),
        url: text(object, "URL"),
        thumbnail_url: text(object, "ThumbnailURL"),
        deletion_url: text(object, "DeletionURL"),
        shortened_url: text(object, "ShortenedURL"),
        tags,
    }
}

/// Converts the entries of the wrapped array to items; a file that already holds a bracketed array arrives
/// double-wrapped, so one array level is flattened. Anything that is not an object is an error.
fn items_from_values(values: &[Value]) -> Result<Vec<HistoryItem>, HistoryError> {
    let mut items = Vec::new();
    // Each top-level entry is an object or an array of objects
    for value in values {
        // An array entry is flattened one level; anything else is the entry itself
        let entries = match value {
            Value::Array(inner) => inner.as_slice(),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Object(_) => {
                std::slice::from_ref(value)
            }
        };
        // Every entry must be an object
        for entry in entries {
            let object = entry
                .as_object()
                .ok_or_else(|| HistoryError::Json("an entry is not a JSON object".to_owned()))?;
            items.push(item_from_object(object));
        }
    }
    Ok(items)
}

/// The byte ranges of the top-level objects whose closing brace was seen, plus whether an object was left open.
fn complete_objects(text: &str) -> (Vec<(usize, usize)>, bool) {
    let mut ranges = Vec::new();
    let mut depth = 0_usize;
    let mut start = 0_usize;
    let mut in_string = false;
    let mut escaped = false;
    // Brace counting that ignores braces inside strings (all structural characters are ASCII, so bytes are safe)
    for (index, byte) in text.bytes().enumerate() {
        // Inside a string only the closing quote matters; a backslash skips the next byte
        if in_string {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_string = false;
            }
            continue;
        }
        // Quote, open brace and close brace change the state; every other byte is ignored
        match byte {
            b'"' => in_string = true,
            b'{' => {
                // The outermost brace starts a candidate object
                if depth == 0 {
                    start = index;
                }
                depth = depth.saturating_add(1);
            }
            b'}' => {
                // A stray closing brace at depth 0 is ignored here; the gap check rejects it later
                if depth > 0 {
                    depth = depth.saturating_sub(1);
                    // An object counts only when its closing brace was seen
                    if depth == 0 {
                        ranges.push((start, index.saturating_add(1)));
                    }
                }
            }
            _ => {}
        }
    }
    (ranges, depth > 0 || in_string)
}

/// Whether the text between objects holds only whitespace and commas.
fn is_separator(gap: &str) -> bool {
    gap.chars().all(|c| c.is_whitespace() || c == ',')
}

/// Crash recovery: keeps every complete object and drops a broken tail, but only when the file is otherwise clean.
fn recover_truncated(trimmed: &str) -> Result<Vec<HistoryItem>, HistoryError> {
    let (ranges, open_tail) = complete_objects(trimmed);
    let mut items = Vec::new();
    let mut cursor = 0_usize;
    // Each complete object is parsed on its own and must be preceded by a clean separator
    for (from, to) in ranges {
        let gap = trimmed.get(cursor..from).unwrap_or("x");
        // Garbage between objects means the file is malformed, not merely truncated
        if !is_separator(gap) {
            return Err(HistoryError::Json("unexpected text between objects".to_owned()));
        }
        let slice = trimmed.get(from..to).unwrap_or("");
        let value = read_json(slice).map_err(|e| HistoryError::Json(e.to_string()))?;
        items.extend(items_from_values(std::slice::from_ref(&value))?);
        cursor = to;
    }
    let tail = trimmed.get(cursor..).unwrap_or("x");
    // After the last complete object only separators, or one unfinished object, may remain
    if is_separator(tail)
        || (open_tail
            && tail
                .trim_start_matches(|c: char| c.is_whitespace() || c == ',')
                .starts_with('{'))
    {
        Ok(items)
    } else {
        Err(HistoryError::Json("unexpected trailing text".to_owned()))
    }
}

/// Parses a `History.json` text. An empty file has no items; a file cut off mid-append keeps its complete objects;
/// anything else that is not a sequence of JSON objects is an error.
pub fn parse_history_json(text: &str) -> Result<Vec<HistoryItem>, HistoryError> {
    // 1. Empty file → no history (a BOM is not content)
    let trimmed = text.trim_start_matches('\u{feff}').trim();
    // Nothing to read
    if trimmed.is_empty() {
        // An empty list, not an error
        return Ok(Vec::new());
    }
    // 2. Wrap in brackets like the original, then parse
    let wrapped = format!("[{trimmed}]");
    // The wrapped text is an array of entries when the file is well-formed
    match read_json(&wrapped) {
        Ok(Value::Array(values)) => items_from_values(&values),
        Ok(_) => Err(HistoryError::Json("not a sequence of objects".to_owned())),
        Err(error) => {
            // 3. Only a file that starts with an object can be a crash-truncated append; anything else is malformed
            if trimmed.starts_with('{') {
                recover_truncated(trimmed).map_err(|recover| {
                    // Report the first parse error when recovery fails for a reason of its own
                    HistoryError::Json(format!("{error}; {recover}"))
                })
            } else {
                Err(HistoryError::Json(error.to_string()))
            }
        }
    }
}

/// The JSON object of an item; empty and null fields are not written (`DefaultValueHandling.Ignore`).
fn object_from_item(item: &HistoryItem) -> Object {
    let mut object = Object::new();
    let fields = [
        ("FileName", &item.file_name),
        ("FilePath", &item.file_path),
        ("DateTime", &item.date_time),
        ("Type", &item.item_type),
        ("Host", &item.host),
        ("URL", &item.url),
        ("ThumbnailURL", &item.thumbnail_url),
        ("DeletionURL", &item.deletion_url),
        ("ShortenedURL", &item.shortened_url),
    ];
    // Only non-empty strings are written
    for (key, value) in fields {
        // Absent and empty strings are skipped
        if let Some(v) = value.as_deref().filter(|v| !v.is_empty()) {
            object.insert(key, Value::String(v.to_owned()));
        }
    }
    // Tags keep their order; a valueless tag (Favorite) is written as null like the original dictionary
    if let Some(tags) = &item.tags {
        let mut map = Object::new();
        // One member per tag, in order
        for (key, value) in tags.iter() {
            map.insert(key, value.map_or(Value::Null, |v| Value::String(v.to_owned())));
        }
        object.insert("Tags", Value::Object(map));
    }
    object
}

/// The text to append for `items`; `first` is true when the file is empty (no leading separator).
pub fn format_history_json_append(items: &[HistoryItem], first: bool) -> String {
    let mut out = String::new();
    // Every item but the very first of an empty file is preceded by ",\r\n"
    for (index, item) in items.iter().enumerate() {
        // The separator is written before every item except the first one of an empty file
        if !(first && index == 0) {
            out.push_str(",\r\n");
        }
        // Writing a flat string-only object cannot exceed the writer's limits; a failure writes nothing for the item
        if let Ok(json) = write_json(
            &Value::Object(object_from_item(item)),
            WriteOptions { eol: Eol::CrLf },
        ) {
            out.push_str(&json);
        }
    }
    out
}
