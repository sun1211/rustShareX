//! The emoji catalog of the picker (S-ED-06). Ported from `$TS packages/ui-dom/src/editor/pickers/emoji-data.ts`.

use std::sync::OnceLock;

/// One catalog entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Emoji {
    /// CLDR name.
    pub name: &'static str,
    /// Group name.
    pub group: &'static str,
    /// Code points, as in the file (`1f600` or `1f468-200d-1f4bb`).
    pub sequence: &'static str,
    /// Search keywords.
    pub keywords: &'static str,
}

/// How many emojis the catalog holds.
pub const EMOJI_COUNT: usize = 1595;

/// Tab separated rows: name, group, code points, keywords.
const DATA: &str = include_str!("../data/emoji.tsv");

/// The whole catalog, parsed once.
fn catalog() -> &'static [Emoji] {
    static CATALOG: OnceLock<Vec<Emoji>> = OnceLock::new();
    // Parse the rows on first use; a row with fewer than three fields is dropped
    CATALOG.get_or_init(|| {
        DATA.lines()
            .filter_map(|line| {
                let mut f = line.split('\t');
                Some(Emoji {
                    name: f.next()?,
                    group: f.next()?,
                    sequence: f.next()?,
                    keywords: f.next().unwrap_or(""),
                })
            })
            .collect()
    })
}

/// The groups in catalog order.
#[must_use]
pub fn groups() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    // Keep the first appearance of each group
    for e in catalog() {
        // Skip groups already seen
        if !out.contains(&e.group) {
            out.push(e.group);
        }
    }
    out
}

/// The text of an emoji: its code points joined.
#[must_use]
pub fn emoji_text(emoji: &Emoji) -> String {
    emoji
        .sequence
        .split([' ', '-'])
        .filter_map(|cp| u32::from_str_radix(cp, 16).ok().and_then(char::from_u32))
        .collect()
}

/// Emojis of `group` (`All` for every group) whose name or keywords contain `query`, ignoring case.
#[must_use]
pub fn search_emoji(query: &str, group: &str) -> Vec<Emoji> {
    let needle = query.trim().to_lowercase();
    catalog()
        .iter()
        // Group filter, then the text filter over name and keywords
        .filter(|e| group == "All" || e.group == group)
        .filter(|e| {
            needle.is_empty()
                || e.name.to_lowercase().contains(&needle)
                || e.keywords.to_lowercase().contains(&needle)
        })
        .cloned()
        .collect()
}

/// The line above the grid.
#[must_use]
pub fn emoji_summary(query: &str, group: &str, count: usize) -> String {
    // A query wins over the group
    if !query.trim().is_empty() {
        format!("Search results • {count} matches")
    } else if group != "All" {
        format!("{group} • {count} emojis")
    } else {
        "Browse emojis".to_owned()
    }
}
