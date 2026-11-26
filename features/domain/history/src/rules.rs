//! Pure rules of the history feature: when a task is saved, what row it becomes, favourites, tags and file names.
//!
//! Original: `TaskManager.TaskCompleted` (history part), `HistoryItem`. Ported from: `$TS packages/core/src/features/
//! history/completion.ts` (`decideCompletion`), `history-actions-service.ts` (`itemFor`, favourite, tag).

use crate::model::{CompletionParams, DataType, RecordParams};
use sx_platform::history_db::{FAVORITE_TAG, HistoryItem};

/// The tag the history window edits.
pub const TAG_KEY: &str = "Tag";
/// Tag with the title of the captured window.
pub const WINDOW_TITLE_TAG: &str = "WindowTitle";
/// Tag with the process of the captured window.
pub const PROCESS_NAME_TAG: &str = "ProcessName";

/// Whether a finished task is written to history: it has a result, the setting is on, and with the URL check on it
/// also has a URL.
pub fn should_save(c: &CompletionParams) -> bool {
    // No result or the setting off: nothing to record.
    if !c.has_result || !c.history_save_tasks {
        return false;
    }
    // With the URL check on a task without a URL is skipped; otherwise it is saved.
    !c.history_check_url || c.has_url
}

/// The history row of a finished task.
pub fn item_for(r: &RecordParams) -> HistoryItem {
    let mut item = HistoryItem {
        file_name: r.file_name.clone(),
        file_path: r.file_path.clone().unwrap_or_default(),
        date_time: r.date_time.clone(),
        // The data type names the stored kind.
        item_type: match r.data_type {
            DataType::Image => "Image",
            DataType::Text => "Text",
            DataType::File => "File",
        }
        .to_owned(),
        host: r.host.clone().unwrap_or_default(),
        url: r.url.clone().unwrap_or_default(),
        thumbnail_url: r.thumbnail_url.clone().unwrap_or_default(),
        deletion_url: r.deletion_url.clone().unwrap_or_default(),
        short_url: r.shortened_url.clone().unwrap_or_default(),
        ..HistoryItem::default()
    };
    // Capture context becomes a tag only when it has text.
    for (key, value) in [
        (WINDOW_TITLE_TAG, &r.window_title),
        (PROCESS_NAME_TAG, &r.process_name),
    ] {
        // Only text counts as context.
        if let Some(text) = value.as_ref().filter(|t| !t.is_empty()) {
            item.tags.insert(key.to_owned(), Some(text.clone()));
        }
    }
    item
}

/// Flips the favourite tag (stored without a value).
pub fn toggle_favorite(item: &mut HistoryItem) {
    // Present: remove it; absent: add it.
    if item.tags.remove(FAVORITE_TAG).is_none() {
        item.tags.insert(FAVORITE_TAG.to_owned(), None);
    }
}

/// Sets the custom tag; `None` or an empty text removes it. Other tags stay.
pub fn set_tag(item: &mut HistoryItem, tag: Option<&str>) {
    // A non-empty text sets the tag, anything else clears it.
    match tag.filter(|t| !t.is_empty()) {
        // A text replaces the previous value.
        Some(text) => {
            item.tags.insert(TAG_KEY.to_owned(), Some(text.to_owned()));
        }
        // No text clears the tag.
        None => {
            item.tags.remove(TAG_KEY);
        }
    }
}

/// A new file name must be one plain name: not empty, not a dot name, no separators and no NUL, so a rename can never
/// leave the folder of the file.
pub fn valid_file_name(name: &str) -> bool {
    // Empty and dot names are refused.
    if name.is_empty() || name == "." || name == ".." {
        return false;
    }
    // Any separator or NUL would turn the name into a path.
    !name.contains(['/', '\\', '\0'])
}
