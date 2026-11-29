//! Pure helpers of the metadata window: search, grouping, the copy text and URL detection.
//! Ported from: `$TS packages/ui-dom/src/tools/metadata/metadata-window.tsx` (helpers).

use sx_metadata::MetadataValue;

/// The rows whose group, tag or value contains the search text (case-insensitive); a blank search keeps all.
pub fn filter_rows(rows: &[MetadataValue], query: &str) -> Vec<MetadataValue> {
    let needle = query.trim().to_lowercase();
    // A blank search keeps every row
    if needle.is_empty() {
        return rows.to_vec();
    }
    rows.iter()
        .filter(|r| {
            // The needle may be in any of the three columns
            [&r.group, &r.tag, &r.value]
                .iter()
                .any(|f| f.to_lowercase().contains(&needle))
        })
        .cloned()
        .collect()
}

/// The rows grouped by group name, in order of first appearance.
pub fn group_rows(rows: &[MetadataValue]) -> Vec<(String, Vec<MetadataValue>)> {
    let mut groups: Vec<(String, Vec<MetadataValue>)> = Vec::new();
    // Each row joins its group, which is created at first sight
    for row in rows {
        // Each case has its own outcome
        match groups.iter_mut().find(|(g, _)| *g == row.group) {
            Some((_, list)) => list.push(row.clone()),
            None => groups.push((row.group.clone(), vec![row.clone()])),
        }
    }
    groups
}

/// The tab separated text of the rows, one line each (what Copy all puts on the clipboard).
pub fn rows_as_text(rows: &[MetadataValue]) -> String {
    rows.iter()
        .map(|r| format!("{}\t{}\t{}", r.group, r.tag, r.value))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Whether the whole value is one http(s) URL (only those become links).
pub fn is_url(value: &str) -> bool {
    // Anything with spaces is prose, not a link
    if value.chars().any(char::is_whitespace) {
        return false;
    }
    value.starts_with("http://") || value.starts_with("https://")
}
