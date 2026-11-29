//! What the browser shows and how it orders it: folders before files, the column sort, the search filter, size
//! text and the status summary.
//!
//! Original: `RemoteStorageBrowserViewModel`. Ported from: `$TS features/remote-storage/browser-model.ts`.

use std::cmp::Ordering;

/// One listed entry.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteItem {
    /// The last path segment.
    pub name: String,
    /// The full path on the server, or the key in the bucket (no leading slash for S3).
    pub path: String,
    /// A folder.
    pub is_directory: bool,
    /// Size in bytes (files).
    pub size: Option<u64>,
    /// Last modification, epoch milliseconds.
    pub modified_ms: Option<u64>,
}

/// The sortable columns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowserColumn {
    /// By name.
    Name,
    /// By size.
    Size,
    /// By modification date.
    Modified,
}

/// What is listed: the counts and the total size of the files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Summary {
    /// Number of files.
    pub files: usize,
    /// Number of folders.
    pub folders: usize,
    /// Sum of the file sizes.
    pub total_bytes: u64,
}

/// Names compare without regard to case.
fn by_name(a: &RemoteItem, b: &RemoteItem) -> Ordering {
    a.name.to_lowercase().cmp(&b.name.to_lowercase())
}

/// Folders first, then the chosen column; the direction applies inside each group.
pub fn sort_items(items: &[RemoteItem], column: BrowserColumn, ascending: bool) -> Vec<RemoteItem> {
    let compare = |a: &RemoteItem, b: &RemoteItem| -> Ordering {
        // Size and date sort by value (a missing value counts as 0), the name breaks ties
        let primary = match column {
            BrowserColumn::Size => a.size.unwrap_or(0).cmp(&b.size.unwrap_or(0)),
            BrowserColumn::Modified => a.modified_ms.unwrap_or(0).cmp(&b.modified_ms.unwrap_or(0)),
            BrowserColumn::Name => Ordering::Equal,
        };
        primary.then_with(|| by_name(a, b))
    };
    let mut sorted = items.to_vec();
    sorted.sort_by(|a, b| {
        // Folders stay above files whatever the direction
        if a.is_directory != b.is_directory {
            return if a.is_directory {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
        let order = compare(a, b);
        // The direction applies inside the group
        if ascending { order } else { order.reverse() }
    });
    sorted
}

/// The items whose name contains the text (case-insensitive); an empty text keeps all.
pub fn filter_items(items: &[RemoteItem], query: &str) -> Vec<RemoteItem> {
    let needle = query.trim().to_lowercase();
    // Nothing to look for keeps everything
    if needle.is_empty() {
        return items.to_vec();
    }
    items
        .iter()
        .filter(|item| item.name.to_lowercase().contains(&needle))
        .cloned()
        .collect()
}

/// "512 B", "1.5 KB", "3.2 MB" ... (binary steps, one decimal from KB up).
pub fn format_size(bytes: u64) -> String {
    // Below 1 KB the exact byte count shows
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    // Precision loss above 2^53 bytes is far beyond what one decimal shows
    #[allow(clippy::cast_precision_loss)]
    let mut value = bytes as f64 / 1024.0;
    let mut unit = 0;
    // Step up while the number is 1024 or more
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

/// The parent folder of a path; "/" stays "/" and a bucket root stays "".
pub fn parent_folder(path: &str) -> String {
    let trimmed = path.trim_end_matches('/');
    // The server root is its own parent
    if trimmed.is_empty() && path.starts_with('/') {
        return "/".to_owned();
    }
    // Where the last slash sits decides the parent
    match trimmed.rfind('/') {
        // No slash left: the bucket root
        None => String::new(),
        // A single leading slash: the server root
        Some(0) => "/".to_owned(),
        Some(cut) => trimmed[..cut].to_owned(),
    }
}

/// The counts and the total size of the files listed.
pub fn summary_of(items: &[RemoteItem]) -> Summary {
    let folders = items.iter().filter(|i| i.is_directory).count();
    Summary {
        files: items.len() - folders,
        folders,
        total_bytes: items
            .iter()
            .filter(|i| !i.is_directory)
            .map(|i| i.size.unwrap_or(0))
            .sum(),
    }
}

/// The path of a new item named `name` inside `folder`.
pub fn child_path(folder: &str, name: &str) -> String {
    match folder {
        // A bucket root: the key is the name
        "" => name.to_owned(),
        "/" => format!("/{name}"),
        _ => format!("{}/{name}", folder.trim_end_matches('/')),
    }
}
