//! What the history windows decide: the filter a state stands for, the selection rules, the actions of an item and their
//! keys, the empty states and the suggestions.
//!
//! Original: `HistoryWindow`, `ImageHistoryWindow` code-behind. Ported from: `$TS packages/core/src/features/history/
//! window-model.ts` (`filterFromState`, `selectRows`, `searchSuggestions`, `distinctValues`).

use crate::model::{FilterParams, RowDto};
use egui::Key;
use std::collections::BTreeSet;

/// The tag that marks a favourite.
const FAVORITE_TAG: &str = "Favorite";
/// How many suggestions the search box offers.
const MAX_SUGGESTIONS: usize = 8;
/// File extensions of pictures.
const PICTURE_EXTENSIONS: [&str; 9] = ["png", "jpg", "jpeg", "gif", "bmp", "webp", "tif", "tiff", "ico"];
/// File extensions of videos.
const VIDEO_EXTENSIONS: [&str; 5] = ["mp4", "webm", "mkv", "mov", "avi"];

/// Digits grouped by threes with commas (`1,234`).
pub fn grouped(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    // A comma goes in front of every group of three digits counted from the right
    for (i, c) in digits.chars().enumerate() {
        // A comma goes before every group of three digits, counted from the right
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Whether the row is a favourite.
pub fn is_favorite(row: &RowDto) -> bool {
    row.item.tags.contains_key(FAVORITE_TAG)
}

/// The name to show for a row: its file name, else the last part of its path.
pub fn name_of(row: &RowDto) -> String {
    // The file name wins; a row without one shows the end of its path
    if !row.item.file_name.is_empty() {
        return row.item.file_name.clone();
    }
    row.item
        .file_path
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .to_owned()
}

/// The date column: `YYYY-MM-DD HH:MM` of the stored ISO text.
pub fn date_text(iso: &str) -> String {
    // The stored text is `2026-10-01T10:31:00…`; the list shows the first sixteen characters with a space
    iso.chars().take(16).collect::<String>().replacen('T', " ", 1)
}

/// The filter inputs of the window.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filters {
    /// The search box.
    pub search: String,
    /// Only favourites.
    pub favorites: bool,
    /// The advanced file-name filter.
    pub name: String,
    /// The advanced URL filter.
    pub url: String,
    /// The type filter is on.
    pub type_on: bool,
    /// The chosen type.
    pub item_type: String,
    /// The host filter is on.
    pub host_on: bool,
    /// The chosen host.
    pub host: String,
    /// The date range is on.
    pub date_on: bool,
    /// First day (`YYYY-MM-DD`).
    pub from: String,
    /// Last day (`YYYY-MM-DD`).
    pub to: String,
}

impl Filters {
    /// The query the inputs stand for. The search box and the advanced name both filter file names; a plain word matches
    /// anywhere in the name and in the tags.
    pub fn params(&self) -> FilterParams {
        // The search box wins over the advanced name
        let text = if self.search.is_empty() {
            &self.name
        } else {
            &self.search
        };
        // Without wildcards the text is a substring match
        let filename = if text.is_empty() || text.contains(['*', '?']) {
            text.clone()
        } else {
            format!("*{text}*")
        };
        FilterParams {
            filename,
            url: self.url.clone(),
            filter_date: self.date_on,
            from_date: Some(self.from.clone()).filter(|d| self.date_on && !d.is_empty()),
            to_date: Some(self.to.clone()).filter(|d| self.date_on && !d.is_empty()),
            filter_type: self.type_on,
            item_type: self.item_type.clone(),
            filter_host: self.host_on,
            host: self.host.clone(),
            filter_favorites: self.favorites,
            max_item_count: 0,
            search_in_tags: !self.search.is_empty(),
        }
    }

    /// Whether any input narrows the list (decides which empty text shows).
    pub fn is_active(&self) -> bool {
        *self != Filters::default()
    }

    /// Reset filters: everything but the search text and the favourites switch goes back to its start.
    pub fn reset_advanced(&mut self) {
        *self = Filters {
            search: std::mem::take(&mut self.search),
            favorites: self.favorites,
            ..Filters::default()
        };
    }
}

/// Which rows are selected, by index into the list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    /// The selected indices.
    pub items: BTreeSet<usize>,
    /// Where a Shift-click range starts.
    anchor: Option<usize>,
}

impl Selection {
    /// A click on row `index`: Shift selects the range from the anchor, Ctrl toggles, a plain click selects only it.
    pub fn click(&mut self, index: usize, ctrl: bool, shift: bool, single: bool) {
        // Single-selection lists ignore the modifiers
        if single {
            self.select_only(index);
            return;
        }
        // Shift ranges, Ctrl toggles and a plain click selects one row
        match (shift, ctrl) {
            // A range from the anchor (the clicked row when there is none)
            (true, _) => {
                let from = self.anchor.unwrap_or(index);
                self.items = (from.min(index)..=from.max(index)).collect();
            }
            // Ctrl flips one row and moves the anchor to it
            (false, true) => {
                // A selected row leaves, any other joins
                if !self.items.remove(&index) {
                    self.items.insert(index);
                }
                self.anchor = Some(index);
            }
            // A plain click
            (false, false) => self.select_only(index),
        }
    }

    /// Selects one row and makes it the anchor.
    pub fn select_only(&mut self, index: usize) {
        self.items = BTreeSet::from([index]);
        self.anchor = Some(index);
    }

    /// Moves the selection by `delta` rows (arrow keys), staying inside `len` rows.
    pub fn step(&mut self, delta: isize, len: usize) {
        // An empty list has nothing to select
        if len == 0 {
            return;
        }
        let current = self.items.iter().next_back().copied();
        // From nothing, Down starts at the top and Up at the bottom
        let next = match (current, delta.is_negative()) {
            (None, false) => 0,
            (None, true) => len - 1,
            (Some(i), _) => i.saturating_add_signed(delta).min(len - 1),
        };
        self.select_only(next);
    }

    /// Drops indices that left the list.
    pub fn retain_below(&mut self, len: usize) {
        self.items.retain(|i| *i < len);
    }

    /// The database ids of the selected rows.
    pub fn ids(&self, rows: &[RowDto]) -> Vec<i64> {
        self.items
            .iter()
            .filter_map(|i| rows.get(*i))
            .map(|r| r.id)
            .collect()
    }
}

/// What the item menu and the keys can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Open the URL.
    OpenUrl,
    /// Open the shortened URL.
    OpenShortUrl,
    /// Open the thumbnail URL.
    OpenThumbnailUrl,
    /// Open the deletion URL.
    OpenDeletionUrl,
    /// Open the file.
    OpenFile,
    /// Show the file in its folder.
    OpenFolder,
    /// Copy the URL.
    CopyUrl,
    /// Copy the shortened URL.
    CopyShortUrl,
    /// Copy the thumbnail URL.
    CopyThumbnailUrl,
    /// Copy the deletion URL.
    CopyDeletionUrl,
    /// Copy the file path.
    CopyPath,
    /// Copy the file name.
    CopyName,
    /// Copy the folder.
    CopyFolder,
    /// Flip the favourite tag.
    ToggleFavorite,
    /// Ask for a tag.
    EditTag,
    /// Ask for a new file name.
    Rename,
    /// Ask, then delete the rows.
    Delete,
    /// Ask, then delete the rows and their files.
    DeleteFile,
}

impl Action {
    /// The translation key of the menu entry.
    pub fn label_key(self, favorite: bool) -> &'static str {
        match self {
            Action::OpenUrl => "hist.act.open.url",
            Action::OpenShortUrl => "hist.act.open.short.url",
            Action::OpenThumbnailUrl => "hist.act.open.thumbnail.url",
            Action::OpenDeletionUrl => "hist.act.open.deletion.url",
            Action::OpenFile => "hist.act.open.file",
            Action::OpenFolder => "hist.act.open.folder",
            Action::CopyUrl => "hist.act.copy.url",
            Action::CopyShortUrl => "hist.act.copy.short.url",
            Action::CopyThumbnailUrl => "hist.act.copy.thumbnail.url",
            Action::CopyDeletionUrl => "hist.act.copy.deletion.url",
            Action::CopyPath => "hist.act.copy.path",
            Action::CopyName => "hist.act.copy.name",
            Action::CopyFolder => "hist.act.copy.folder",
            // The favourite entry names what it will do
            Action::ToggleFavorite if favorite => "hist.act.unfavorite",
            Action::ToggleFavorite => "hist.act.favorite",
            Action::EditTag => "hist.act.edit.tag",
            Action::Rename => "hist.act.rename",
            Action::Delete => "hist.act.delete",
            Action::DeleteFile => "hist.act.delete.file",
        }
    }

    /// The stable id suffix of the menu entry.
    pub fn id(self) -> &'static str {
        match self {
            Action::OpenUrl => "open-url",
            Action::OpenShortUrl => "open-short-url",
            Action::OpenThumbnailUrl => "open-thumbnail-url",
            Action::OpenDeletionUrl => "open-deletion-url",
            Action::OpenFile => "open-file",
            Action::OpenFolder => "open-folder",
            Action::CopyUrl => "copy-url",
            Action::CopyShortUrl => "copy-short-url",
            Action::CopyThumbnailUrl => "copy-thumbnail-url",
            Action::CopyDeletionUrl => "copy-deletion-url",
            Action::CopyPath => "copy-path",
            Action::CopyName => "copy-name",
            Action::CopyFolder => "copy-folder",
            Action::ToggleFavorite => "favorite",
            Action::EditTag => "edit-tag",
            Action::Rename => "rename",
            Action::Delete => "delete",
            Action::DeleteFile => "delete-file",
        }
    }

    /// The shortcut hint shown in the menu.
    pub fn shortcut(self) -> Option<&'static str> {
        match self {
            Action::OpenUrl => Some("Enter"),
            Action::OpenFile => Some("Ctrl+Enter"),
            Action::OpenFolder => Some("Shift+Enter"),
            Action::CopyUrl => Some("Ctrl+C"),
            Action::CopyPath => Some("Ctrl+Shift+C"),
            Action::Delete => Some("Delete"),
            Action::DeleteFile => Some("Shift+Delete"),
            Action::OpenShortUrl
            | Action::OpenThumbnailUrl
            | Action::OpenDeletionUrl
            | Action::CopyShortUrl
            | Action::CopyThumbnailUrl
            | Action::CopyDeletionUrl
            | Action::CopyName
            | Action::CopyFolder
            | Action::ToggleFavorite
            | Action::EditTag
            | Action::Rename => None,
        }
    }

    /// The group the action belongs to in the menu; a divider separates the groups.
    pub fn group(self) -> u8 {
        match self {
            Action::OpenUrl
            | Action::OpenShortUrl
            | Action::OpenThumbnailUrl
            | Action::OpenDeletionUrl
            | Action::OpenFile
            | Action::OpenFolder => 0,
            Action::CopyUrl
            | Action::CopyShortUrl
            | Action::CopyThumbnailUrl
            | Action::CopyDeletionUrl
            | Action::CopyPath
            | Action::CopyName
            | Action::CopyFolder => 1,
            Action::ToggleFavorite | Action::EditTag | Action::Rename => 2,
            Action::Delete | Action::DeleteFile => 3,
        }
    }
}

/// Every action in menu order.
const ALL_ACTIONS: [Action; 18] = [
    Action::OpenUrl,
    Action::OpenShortUrl,
    Action::OpenThumbnailUrl,
    Action::OpenDeletionUrl,
    Action::OpenFile,
    Action::OpenFolder,
    Action::CopyUrl,
    Action::CopyShortUrl,
    Action::CopyThumbnailUrl,
    Action::CopyDeletionUrl,
    Action::CopyPath,
    Action::CopyName,
    Action::CopyFolder,
    Action::ToggleFavorite,
    Action::EditTag,
    Action::Rename,
    Action::Delete,
    Action::DeleteFile,
];

/// The actions that apply to the selection, in menu order. Entries that need data the first row lacks are left out;
/// tag and rename need exactly one row.
pub fn actions_for(rows: &[&RowDto]) -> Vec<Action> {
    // No selection, no menu
    let Some(first) = rows.first() else {
        return Vec::new();
    };
    let one = rows.len() == 1;
    let item = &first.item;
    ALL_ACTIONS
        .into_iter()
        // Each action stays only when the row has what it needs
        .filter(|a| match a {
            Action::OpenUrl | Action::CopyUrl => !item.url.is_empty(),
            Action::OpenShortUrl | Action::CopyShortUrl => !item.short_url.is_empty(),
            Action::OpenThumbnailUrl | Action::CopyThumbnailUrl => !item.thumbnail_url.is_empty(),
            Action::OpenDeletionUrl | Action::CopyDeletionUrl => !item.deletion_url.is_empty(),
            Action::OpenFile
            | Action::OpenFolder
            | Action::CopyPath
            | Action::CopyName
            | Action::CopyFolder => !item.file_path.is_empty(),
            Action::EditTag => one,
            Action::Rename => one && !item.file_path.is_empty(),
            Action::ToggleFavorite | Action::Delete | Action::DeleteFile => true,
        })
        .collect()
}

/// The action a key press stands for; typing in a text box never reaches here.
pub fn action_for_key(key: Key, ctrl: bool, shift: bool) -> Option<Action> {
    match (key, ctrl, shift) {
        (Key::Enter, false, false) => Some(Action::OpenUrl),
        (Key::Enter, true, false) => Some(Action::OpenFile),
        (Key::Enter, false, true) => Some(Action::OpenFolder),
        (Key::C, true, false) => Some(Action::CopyUrl),
        (Key::C, true, true) => Some(Action::CopyPath),
        (Key::Delete, false, false) => Some(Action::Delete),
        (Key::Delete, false, true) => Some(Action::DeleteFile),
        // Everything else belongs to someone else
        _ => None,
    }
}

/// The text a copy action puts on the clipboard, if the row has it.
pub fn copy_text(action: Action, row: &RowDto) -> Option<String> {
    let item = &row.item;
    // The text each copy action puts on the clipboard
    let text = match action {
        Action::CopyUrl => item.url.clone(),
        Action::CopyShortUrl => item.short_url.clone(),
        Action::CopyThumbnailUrl => item.thumbnail_url.clone(),
        Action::CopyDeletionUrl => item.deletion_url.clone(),
        Action::CopyPath => item.file_path.clone(),
        Action::CopyName => name_of(row),
        Action::CopyFolder => std::path::Path::new(&item.file_path)
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default(),
        Action::OpenUrl
        | Action::OpenShortUrl
        | Action::OpenThumbnailUrl
        | Action::OpenDeletionUrl
        | Action::OpenFile
        | Action::OpenFolder
        | Action::ToggleFavorite
        | Action::EditTag
        | Action::Rename
        | Action::Delete
        // The other actions copy nothing
        | Action::DeleteFile => return None,
    };
    Some(text).filter(|t| !t.is_empty())
}

/// What an open action launches: `(kind, target)` for `history.launch`.
pub fn launch_of(action: Action, row: &RowDto) -> Option<(&'static str, String)> {
    let item = &row.item;
    // The target each open action hands to the launcher
    let launch = match action {
        Action::OpenUrl => ("url", item.url.clone()),
        Action::OpenShortUrl => ("url", item.short_url.clone()),
        Action::OpenThumbnailUrl => ("url", item.thumbnail_url.clone()),
        Action::OpenDeletionUrl => ("url", item.deletion_url.clone()),
        Action::OpenFile => ("path", item.file_path.clone()),
        Action::OpenFolder => ("reveal", item.file_path.clone()),
        Action::CopyUrl
        | Action::CopyShortUrl
        | Action::CopyThumbnailUrl
        | Action::CopyDeletionUrl
        | Action::CopyPath
        | Action::CopyName
        | Action::CopyFolder
        | Action::ToggleFavorite
        | Action::EditTag
        | Action::Rename
        | Action::Delete
        // The other actions launch nothing
        | Action::DeleteFile => return None,
    };
    Some(launch).filter(|(_, target)| !target.is_empty())
}

/// File names and tag values that start with the typed text, without repeats, for the search box.
pub fn suggestions(rows: &[RowDto], typed: &str) -> Vec<String> {
    // Nothing typed, nothing to suggest
    if typed.is_empty() {
        return Vec::new();
    }
    let needle = typed.to_lowercase();
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    // Names first, then tag values, in list order
    let tag_values = rows
        .iter()
        .flat_map(|r| r.item.tags.values().flatten().cloned().collect::<Vec<_>>());
    // Names and tag values are the candidates
    for text in rows.iter().map(name_of).chain(tag_values) {
        let lower = text.to_lowercase();
        // A candidate counts when it starts with the text, is not the text itself and is new
        if lower.starts_with(&needle) && lower != needle && seen.insert(text.clone()) {
            out.push(text);
        }
        // The box offers a handful only
        if out.len() == MAX_SUGGESTIONS {
            break;
        }
    }
    out
}

/// The distinct non-empty values a column holds, sorted.
pub fn distinct(rows: &[RowDto], pick: impl Fn(&RowDto) -> &str) -> Vec<String> {
    let set: BTreeSet<&str> = rows.iter().map(&pick).filter(|v| !v.is_empty()).collect();
    set.into_iter().map(str::to_owned).collect()
}

/// Whether the file name ends in one of the extensions.
fn has_extension(row: &RowDto, extensions: &[&str]) -> bool {
    let name = name_of(row).to_lowercase();
    extensions.iter().any(|ext| name.ends_with(&format!(".{ext}")))
}

/// Whether the row is a picture or a video by its file name, so the thumbnail grid keeps it.
pub fn is_media(row: &RowDto) -> bool {
    has_extension(row, &PICTURE_EXTENSIONS) || has_extension(row, &VIDEO_EXTENSIONS)
}

/// Whether the row is a video by its file name (it gets a play badge).
pub fn is_video(row: &RowDto) -> bool {
    has_extension(row, &VIDEO_EXTENSIONS)
}

/// Whether the row is a picture by its file name (it can be previewed).
pub fn is_picture(row: &RowDto) -> bool {
    has_extension(row, &PICTURE_EXTENSIONS)
}

/// Writes the picked value (none picked means all) into `chosen` when `picked`; says whether it did.
pub fn apply_pick(chosen: &mut String, index: Option<usize>, values: &[String], picked: bool) -> bool {
    // Nothing happened: leave the value alone
    if !picked {
        return false;
    }
    *chosen = index.and_then(|i| values.get(i).cloned()).unwrap_or_default();
    true
}

impl Filters {
    /// Resets the advanced inputs when `reset`; says whether it did.
    pub fn reset_advanced_if(&mut self, reset: bool) -> bool {
        // Only a click on Reset clears anything
        if reset {
            self.reset_advanced();
        }
        reset
    }
}
