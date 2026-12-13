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
    /// Open the picture in the viewer (image history only).
    OpenImage,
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
    /// Copy the file itself.
    CopyFile,
    /// Copy the picture.
    CopyImage,
    /// Copy the content of the text file.
    CopyText,
    /// Copy an HTML link.
    CopyHtmlLink,
    /// Copy an HTML image.
    CopyHtmlImage,
    /// Copy an HTML image linked to its full size.
    CopyHtmlLinkedImage,
    /// Copy a BBCode link.
    CopyForumLink,
    /// Copy a BBCode image.
    CopyForumImage,
    /// Copy a BBCode image linked to its full size.
    CopyForumLinkedImage,
    /// Copy a Markdown link.
    CopyMarkdownLink,
    /// Copy a Markdown image.
    CopyMarkdownImage,
    /// Copy a Markdown image linked to its full size.
    CopyMarkdownLinkedImage,
    /// Copy the file path.
    CopyPath,
    /// Copy the file name without its extension.
    CopyName,
    /// Copy the file name with its extension.
    CopyNameExt,
    /// Copy the folder.
    CopyFolder,
    /// Flip the favourite tag.
    ToggleFavorite,
    /// Ask for a tag.
    EditTag,
    /// Edit every field of the row.
    EditItem,
    /// Ask for a new file name.
    Rename,
    /// Ask, then delete the rows.
    Delete,
    /// Ask, then delete the rows and their files.
    DeleteFile,
    /// Show the picture in the viewer (history window only).
    ShowImagePreview,
    /// Upload the file.
    Upload,
    /// Edit the picture.
    EditImage,
    /// Trim the video.
    TrimVideo,
    /// Trim the animated GIF.
    TrimGif,
    /// Pin the picture to the screen.
    Pin,
    /// Analyze the picture.
    AnalyzeImage,
}

/// What the menu and the keys know about one action: its ids, its label, its shortcut and its group in each window.
struct Meta {
    action: Action,
    /// Stable id suffix of the menu entry.
    id: &'static str,
    /// Translation key of the label.
    key: &'static str,
    /// Shortcut hint shown in the menu.
    shortcut: Option<&'static str>,
    /// Group in the history window; a divider separates the groups.
    group: u8,
    /// Group in the image history window, whose Copy menu is ordered differently.
    image_group: u8,
}

/// One row of the action table.
const fn meta(
    action: Action,
    id: &'static str,
    key: &'static str,
    shortcut: Option<&'static str>,
    group: u8,
    image_group: u8,
) -> Meta {
    Meta {
        action,
        id,
        key,
        shortcut,
        group,
        image_group,
    }
}

/// Every action in the menu order of the history window (the image window sorts it by its own groups).
const TABLE: [Meta; 40] = [
    meta(
        Action::OpenImage,
        "open-image",
        "hist.act.open.image",
        Some("Enter"),
        0,
        0,
    ),
    meta(
        Action::OpenUrl,
        "open-url",
        "hist.act.open.url",
        Some("Enter"),
        0,
        1,
    ),
    meta(
        Action::OpenShortUrl,
        "open-short-url",
        "hist.act.open.short.url",
        None,
        0,
        1,
    ),
    meta(
        Action::OpenThumbnailUrl,
        "open-thumbnail-url",
        "hist.act.open.thumbnail.url",
        None,
        0,
        1,
    ),
    meta(
        Action::OpenDeletionUrl,
        "open-deletion-url",
        "hist.act.open.deletion.url",
        None,
        0,
        1,
    ),
    meta(
        Action::OpenFile,
        "open-file",
        "hist.act.open.file",
        Some("Ctrl+Enter"),
        0,
        1,
    ),
    meta(
        Action::OpenFolder,
        "open-folder",
        "hist.act.open.folder",
        Some("Shift+Enter"),
        0,
        1,
    ),
    meta(
        Action::CopyUrl,
        "copy-url",
        "hist.act.copy.url",
        Some("Ctrl+C"),
        1,
        2,
    ),
    meta(
        Action::CopyShortUrl,
        "copy-short-url",
        "hist.act.copy.short.url",
        None,
        1,
        2,
    ),
    meta(
        Action::CopyThumbnailUrl,
        "copy-thumbnail-url",
        "hist.act.copy.thumbnail.url",
        None,
        1,
        2,
    ),
    meta(
        Action::CopyDeletionUrl,
        "copy-deletion-url",
        "hist.act.copy.deletion.url",
        None,
        1,
        2,
    ),
    meta(
        Action::CopyFile,
        "copy-file",
        "hist.act.copy.file",
        Some("Shift+C"),
        2,
        3,
    ),
    meta(
        Action::CopyImage,
        "copy-image",
        "hist.act.copy.image",
        Some("Alt+C"),
        2,
        3,
    ),
    meta(Action::CopyText, "copy-text", "hist.act.copy.text", None, 2, 3),
    meta(
        Action::CopyHtmlLink,
        "copy-html-link",
        "hist.act.copy.html.link",
        None,
        3,
        4,
    ),
    meta(
        Action::CopyHtmlImage,
        "copy-html-image",
        "hist.act.copy.html.image",
        None,
        3,
        5,
    ),
    meta(
        Action::CopyHtmlLinkedImage,
        "copy-html-linked-image",
        "hist.act.copy.html.linked",
        None,
        3,
        5,
    ),
    meta(
        Action::CopyForumLink,
        "copy-forum-link",
        "hist.act.copy.forum.link",
        None,
        4,
        5,
    ),
    meta(
        Action::CopyForumImage,
        "copy-forum-image",
        "hist.act.copy.forum.image",
        None,
        4,
        5,
    ),
    meta(
        Action::CopyForumLinkedImage,
        "copy-forum-linked-image",
        "hist.act.copy.forum.linked",
        None,
        4,
        5,
    ),
    meta(
        Action::CopyMarkdownLink,
        "copy-markdown-link",
        "hist.act.copy.markdown.link",
        None,
        5,
        5,
    ),
    meta(
        Action::CopyMarkdownImage,
        "copy-markdown-image",
        "hist.act.copy.markdown.image",
        None,
        5,
        5,
    ),
    meta(
        Action::CopyMarkdownLinkedImage,
        "copy-markdown-linked-image",
        "hist.act.copy.markdown.linked",
        None,
        5,
        5,
    ),
    meta(
        Action::CopyPath,
        "copy-path",
        "hist.act.copy.path",
        Some("Ctrl+Shift+C"),
        6,
        4,
    ),
    meta(Action::CopyName, "copy-name", "hist.act.copy.name", None, 6, 4),
    meta(
        Action::CopyNameExt,
        "copy-name-ext",
        "hist.act.copy.name.ext",
        None,
        6,
        4,
    ),
    meta(
        Action::CopyFolder,
        "copy-folder",
        "hist.act.copy.folder",
        None,
        6,
        4,
    ),
    meta(
        Action::ToggleFavorite,
        "favorite",
        "hist.act.favorite",
        None,
        7,
        6,
    ),
    meta(Action::EditTag, "edit-tag", "hist.act.edit.tag", None, 7, 6),
    meta(Action::EditItem, "edit-item", "hist.act.edit.item", None, 7, 6),
    meta(Action::Rename, "rename", "hist.act.rename", None, 7, 6),
    meta(Action::Delete, "delete", "hist.act.delete", Some("Delete"), 8, 7),
    meta(
        Action::DeleteFile,
        "delete-file",
        "hist.act.delete.file",
        Some("Shift+Delete"),
        8,
        7,
    ),
    meta(
        Action::ShowImagePreview,
        "show-image-preview",
        "hist.act.show.preview",
        None,
        9,
        8,
    ),
    meta(Action::Upload, "upload", "hist.act.upload", Some("Ctrl+U"), 9, 8),
    meta(
        Action::EditImage,
        "edit-image",
        "hist.act.edit.image",
        Some("Ctrl+E"),
        9,
        8,
    ),
    meta(Action::TrimVideo, "trim-video", "hist.act.trim.video", None, 9, 8),
    meta(Action::TrimGif, "trim-gif", "hist.act.trim.gif", None, 9, 8),
    meta(Action::Pin, "pin", "hist.act.pin", Some("Ctrl+P"), 9, 8),
    meta(
        Action::AnalyzeImage,
        "analyze-image",
        "hist.act.analyze.image",
        None,
        9,
        8,
    ),
];

impl Action {
    /// The table row of this action.
    fn meta(self) -> &'static Meta {
        // Every action has a row; the first row only answers if the table lost one
        TABLE.iter().find(|m| m.action == self).unwrap_or(&TABLE[0])
    }

    /// The translation key of the menu entry; the image window says "Toggle favorite" and its Forum entries are named
    /// without "(BBCode)".
    #[allow(clippy::wildcard_enum_match_arm)] // only the entries with their own wording are listed; the rest use the action's key
    pub fn label_key(self, favorite: bool, image: bool) -> &'static str {
        match self {
            // The image history window has one label for both states
            Action::ToggleFavorite if image => "hist.act.toggle.favorite",
            // The favourite entry names what it will do
            Action::ToggleFavorite if favorite => "hist.act.unfavorite",
            // The image window's forum entries are plain "Forum ..."
            Action::CopyForumLink if image => "hist.act.copy.forum.link.image",
            Action::CopyForumImage if image => "hist.act.copy.forum.image.image",
            Action::CopyForumLinkedImage if image => "hist.act.copy.forum.linked.image",
            _ => self.meta().key,
        }
    }

    /// The stable id suffix of the menu entry.
    pub fn id(self) -> &'static str {
        self.meta().id
    }

    /// The shortcut hint shown in the menu.
    pub fn shortcut(self) -> Option<&'static str> {
        self.meta().shortcut
    }

    /// The group the action belongs to in the menu of a window; a divider separates the groups.
    pub fn group(self, image: bool) -> u8 {
        // The image window orders its Copy groups differently
        if image {
            self.meta().image_group
        } else {
            self.meta().group
        }
    }
}

/// The level of the item menu an action lives on: the top level, or the Open or Copy list one click below it (the
/// original's submenus; the toolkit's menu has none, so each list replaces the top level while it is open).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MenuPage {
    /// The top level: Open and Copy entries, then the item's own actions.
    #[default]
    Top,
    /// The Open list.
    Open,
    /// The Copy list.
    Copy,
}

impl MenuPage {
    /// The widget id of the parent entry that opens this list.
    pub fn entry_id(self) -> &'static str {
        match self {
            MenuPage::Open => "s-hist-menu-open",
            MenuPage::Copy => "s-hist-menu-copy",
            MenuPage::Top => "s-hist-menu",
        }
    }

    /// The widget id of the menu while this list shows.
    pub fn menu_id(self) -> &'static str {
        match self {
            MenuPage::Top => "s-hist-menu",
            MenuPage::Open => "s-hist-menu-open-list",
            MenuPage::Copy => "s-hist-menu-copy-list",
        }
    }
}

impl Action {
    /// The menu level of this action.
    #[allow(clippy::wildcard_enum_match_arm)] // the listed actions sit on the Open or Copy page; every other action is on the top level
    pub fn page(self) -> MenuPage {
        match self {
            // The URL, file and folder opens live under Open
            Action::OpenUrl
            | Action::OpenShortUrl
            | Action::OpenThumbnailUrl
            | Action::OpenDeletionUrl
            | Action::OpenFile
            | Action::OpenFolder => MenuPage::Open,
            // Every copy format lives under Copy
            Action::CopyUrl
            | Action::CopyShortUrl
            | Action::CopyThumbnailUrl
            | Action::CopyDeletionUrl
            | Action::CopyFile
            | Action::CopyImage
            | Action::CopyText
            | Action::CopyHtmlLink
            | Action::CopyHtmlImage
            | Action::CopyHtmlLinkedImage
            | Action::CopyForumLink
            | Action::CopyForumImage
            | Action::CopyForumLinkedImage
            | Action::CopyMarkdownLink
            | Action::CopyMarkdownImage
            | Action::CopyMarkdownLinkedImage
            | Action::CopyPath
            | Action::CopyName
            | Action::CopyNameExt
            | Action::CopyFolder => MenuPage::Copy,
            // The rest sits on the top level
            _ => MenuPage::Top,
        }
    }
}

/// What the menu needs to know about one row (`TaskItemStatus` of the original): what it has and what kind of file it is.
struct Status<'a> {
    row: &'a RowDto,
}

impl Status<'_> {
    fn url(&self) -> bool {
        !self.row.item.url.is_empty()
    }
    fn short_url(&self) -> bool {
        !self.row.item.short_url.is_empty()
    }
    fn thumbnail_url(&self) -> bool {
        !self.row.item.thumbnail_url.is_empty()
    }
    fn deletion_url(&self) -> bool {
        !self.row.item.deletion_url.is_empty()
    }
    fn file(&self) -> bool {
        !self.row.item.file_path.is_empty()
    }
    /// The file name the kind rules read.
    fn file_name(&self) -> String {
        name_of(self.row)
    }
    fn image_file(&self) -> bool {
        self.file() && sx_uploaders::file_types::is_image_file_name(&self.file_name())
    }
    fn text_file(&self) -> bool {
        self.file() && sx_uploaders::file_types::is_text_file_name(&self.file_name())
    }
    fn video_file(&self) -> bool {
        self.file() && sx_uploaders::file_types::is_video_file_name(&self.file_name())
    }
    fn gif_file(&self) -> bool {
        self.file() && sx_uploaders::file_types::extension_of(&self.file_name()) == "gif"
    }
    /// The URL points at a picture (query and fragment ignored).
    fn image_url(&self) -> bool {
        is_image_url(&self.row.item.url)
    }
}

/// Whether `url` ends in a picture extension (query and fragment ignored).
fn is_image_url(url: &str) -> bool {
    // Cut the query and fragment first, then judge the last segment's extension
    let path = url.split(['?', '#']).next().unwrap_or("");
    sx_uploaders::file_types::is_image_file_name(path.rsplit('/').next().unwrap_or(""))
}

/// The actions that apply to the selection, in the menu order of the window (`menu.ts` `buildHistoryMenu`): Open, tag,
/// edit, rename and the tools need exactly one row, the URL and path copies any row that has what they need.
pub fn actions_for(rows: &[&RowDto], image: bool) -> Vec<Action> {
    // No selection, no menu
    let Some(first) = rows.first() else {
        return Vec::new();
    };
    let statuses: Vec<Status<'_>> = rows.iter().map(|row| Status { row }).collect();
    let single = rows.len() == 1;
    let first = Status { row: first };
    // `one` asks the only row, `any` asks every selected row
    let one = |ask: &dyn Fn(&Status<'_>) -> bool| single && ask(&first);
    let any = |ask: &dyn Fn(&Status<'_>) -> bool| statuses.iter().any(ask);
    let mut actions: Vec<Action> = TABLE
        .iter()
        .map(|m| m.action)
        // Each action stays only when its rule holds
        .filter(|a| match a {
            Action::OpenImage => image && one(&|s| s.image_file()),
            Action::OpenUrl => one(&|s| s.url()),
            Action::OpenShortUrl => one(&|s| s.short_url()),
            Action::OpenThumbnailUrl => one(&|s| s.thumbnail_url()),
            Action::OpenDeletionUrl => one(&|s| s.deletion_url()),
            Action::OpenFile | Action::OpenFolder | Action::Rename | Action::Upload => one(&|s| s.file()),
            Action::CopyUrl | Action::CopyHtmlLink | Action::CopyForumLink | Action::CopyMarkdownLink => {
                any(&|s| s.url())
            }
            Action::CopyShortUrl => any(&|s| s.short_url()),
            Action::CopyThumbnailUrl => any(&|s| s.thumbnail_url()),
            Action::CopyDeletionUrl => any(&|s| s.deletion_url()),
            Action::CopyFile
            | Action::CopyPath
            | Action::CopyName
            | Action::CopyNameExt
            | Action::CopyFolder => any(&|s| s.file()),
            Action::DeleteFile => any(&|s| s.file()),
            Action::CopyImage | Action::EditImage | Action::Pin | Action::AnalyzeImage => {
                one(&|s| s.image_file())
            }
            Action::ShowImagePreview => !image && one(&|s| s.image_file()),
            Action::CopyText => one(&|s| s.text_file()),
            Action::CopyHtmlImage | Action::CopyForumImage | Action::CopyMarkdownImage => {
                any(&|s| s.image_url())
            }
            Action::CopyHtmlLinkedImage | Action::CopyForumLinkedImage | Action::CopyMarkdownLinkedImage => {
                any(&|s| s.image_url() && s.thumbnail_url())
            }
            Action::EditTag | Action::EditItem => single,
            Action::TrimVideo => one(&|s| s.video_file()),
            Action::TrimGif => one(&|s| s.gif_file()),
            Action::ToggleFavorite | Action::Delete => true,
        })
        .collect();
    // The image window groups its menu differently; the sort keeps the table order inside a group
    actions.sort_by_key(|a| a.group(image));
    actions
}

/// What a key press stands for in the history windows (`historyShortcutAction`); typing in a text box never reaches here.
pub fn action_for_key(key: Key, ctrl: bool, shift: bool, alt: bool) -> Option<Action> {
    match (key, ctrl, shift, alt) {
        (Key::Enter, false, false, false) => Some(Action::OpenUrl),
        (Key::Enter, true, _, _) => Some(Action::OpenFile),
        (Key::Enter, false, true, _) => Some(Action::OpenFolder),
        (Key::Delete, false, false, false) => Some(Action::Delete),
        (Key::Delete, _, true, _) => Some(Action::DeleteFile),
        (Key::C, true, true, false) => Some(Action::CopyPath),
        (Key::C, true, false, false) => Some(Action::CopyUrl),
        (Key::C, false, true, false) => Some(Action::CopyFile),
        (Key::C, false, false, true) => Some(Action::CopyImage),
        (Key::U, true, false, false) => Some(Action::Upload),
        (Key::E, true, false, false) => Some(Action::EditImage),
        (Key::P, true, false, false) => Some(Action::Pin),
        // Everything else belongs to someone else
        _ => None,
    }
}

/// The last path segment (either separator).
fn base_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// The text a link-format action puts on the clipboard for a row, when the row has what the format needs.
#[allow(clippy::wildcard_enum_match_arm)] // only the nine link formats are listed; every other action is no link format
fn link_text(action: Action, row: &RowDto) -> Option<String> {
    // The pattern of the format
    let pattern = match action {
        Action::CopyHtmlLink => sx_tokens::HTML_LINK,
        Action::CopyHtmlImage => sx_tokens::HTML_IMAGE,
        Action::CopyHtmlLinkedImage => sx_tokens::HTML_LINKED_IMAGE,
        Action::CopyForumLink => sx_tokens::FORUM_LINK,
        Action::CopyForumImage => sx_tokens::FORUM_IMAGE,
        Action::CopyForumLinkedImage => sx_tokens::FORUM_LINKED_IMAGE,
        Action::CopyMarkdownLink => sx_tokens::MARKDOWN_LINK,
        Action::CopyMarkdownImage => sx_tokens::MARKDOWN_IMAGE,
        Action::CopyMarkdownLinkedImage => sx_tokens::MARKDOWN_LINKED_IMAGE,
        // The other actions are not link formats
        _ => return None,
    };
    let status = Status { row };
    // A link needs a URL; an image format a picture URL; a linked image also a thumbnail
    let applies = match action {
        Action::CopyHtmlLink | Action::CopyForumLink | Action::CopyMarkdownLink => status.url(),
        Action::CopyHtmlImage | Action::CopyForumImage | Action::CopyMarkdownImage => status.image_url(),
        _ => status.image_url() && status.thumbnail_url(),
    };
    // A row without what the format needs gives no text
    if !applies {
        return None;
    }
    let item = &row.item;
    let value = |text: &str| Some(text.to_owned()).filter(|t| !t.is_empty());
    let info = sx_tokens::UploadInfoInput {
        result: Some(sx_tokens::UploadResult {
            url: value(&item.url),
            shortened_url: value(&item.short_url),
            thumbnail_url: value(&item.thumbnail_url),
            deletion_url: value(&item.deletion_url),
        }),
        ..sx_tokens::UploadInfoInput::default()
    };
    Some(sx_tokens::format_upload_info(pattern, &info))
}

/// The text of one row for a copy action, if the row has it.
#[allow(clippy::wildcard_enum_match_arm)] // the copy actions are listed; the link formats go to `link_text`
fn copy_text_of(action: Action, row: &RowDto) -> Option<String> {
    let item = &row.item;
    // The text each copy action puts on the clipboard
    let text = match action {
        Action::CopyUrl => item.url.clone(),
        Action::CopyShortUrl => item.short_url.clone(),
        Action::CopyThumbnailUrl => item.thumbnail_url.clone(),
        Action::CopyDeletionUrl => item.deletion_url.clone(),
        Action::CopyPath => item.file_path.clone(),
        // The name without its extension, taken from the file path
        Action::CopyName => sx_uploaders::file_types::file_name_without_extension(base_name(&item.file_path)),
        Action::CopyNameExt => base_name(&item.file_path).to_owned(),
        Action::CopyFolder => std::path::Path::new(&item.file_path)
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default(),
        // The link formats have their own rules
        other => return link_text(other, row),
    };
    Some(text).filter(|t| !t.is_empty())
}

/// The text a copy action puts on the clipboard: one line per selected row that has it, joined by CRLF as the original does.
pub fn copy_text(action: Action, rows: &[&RowDto]) -> Option<String> {
    let lines: Vec<String> = rows.iter().filter_map(|row| copy_text_of(action, row)).collect();
    // Nothing to copy when no row has the text
    Some(lines.join("\r\n")).filter(|t| !t.is_empty())
}

/// What an open action launches: `(kind, target)` for `history.launch`.
#[allow(clippy::wildcard_enum_match_arm)] // only the six open actions launch something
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
        // The other actions launch nothing
        _ => return None,
    };
    Some(launch).filter(|(_, target)| !target.is_empty())
}

/// What a double click and Enter open (`TryOpen`): the shortened URL, else the URL, else the file.
pub fn default_open(row: &RowDto) -> Option<Action> {
    let item = &row.item;
    // The first thing the row has wins
    if !item.short_url.is_empty() {
        Some(Action::OpenShortUrl)
    } else if !item.url.is_empty() {
        Some(Action::OpenUrl)
    } else if !item.file_path.is_empty() {
        Some(Action::OpenFile)
    } else {
        None
    }
}

/// Every file name and tag value of the rows, without repeats and blanks, names before the tag values of each row: the
/// candidates the search box filters as the user types (`searchSuggestions`: contains, at most eight, shown by the box).
pub fn suggestion_pool(rows: &[RowDto]) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    // Row by row: the name first, then the tag values
    for row in rows {
        let candidates = std::iter::once(&row.item.file_name).chain(row.item.tags.values().flatten());
        // A candidate counts when it is not empty and is new
        for text in candidates {
            // Blanks and repeats add nothing
            if !text.is_empty() && seen.insert(text.clone()) {
                out.push(text.clone());
            }
        }
    }
    out
}

/// Whether the suggestion list of the search box must open again: the candidates changed since the last frame (the rows
/// behind them arrive after the typing), the field still has the focus and the typed text matches one (the original
/// recomputes its suggestions on every render).
pub fn reopen_suggestions(last: Option<&[String]>, options: &[String], text: &str, focused: bool) -> bool {
    // Only the change of a known pool counts; the first frame has nothing to compare with
    let changed = last.is_some_and(|before| before != options);
    // Without the focus the user is not typing, and without a match there is nothing to show
    changed && focused && !sx_ui_kit::widgets::logic::filter_suggestions(options, text, 8).is_empty()
}

/// `key=value` per line; a tag without a value (Favorite) is the bare key (`tagsToText`).
pub fn tags_to_text(tags: &std::collections::BTreeMap<String, Option<String>>) -> String {
    tags.iter()
        .map(|(key, value)| match value {
            // A tag with a value shows both
            Some(v) if !v.is_empty() => format!("{key}={v}"),
            // A tag without one shows the key only
            _ => key.clone(),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The inverse of [`tags_to_text`]: blank lines are skipped, a line without `=` is a tag without a value (`tagsFromText`).
pub fn tags_from_text(text: &str) -> std::collections::BTreeMap<String, Option<String>> {
    let mut tags = std::collections::BTreeMap::new();
    // One tag per non-blank line
    for line in text.lines() {
        let line = line.trim();
        // Blank lines carry no tag
        if line.is_empty() {
            continue;
        }
        // Without `=` the whole line is the key
        match line.split_once('=') {
            Some((key, value)) => tags.insert(key.trim().to_owned(), Some(value.trim().to_owned())),
            None => tags.insert(line.to_owned(), None),
        };
    }
    tags
}

/// How the image window opens a row (`OpenSelectedItem`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageOpen {
    /// A picture goes to the viewer.
    Viewer,
    /// Text and video open in their application at once.
    Open,
    /// Any other file asks first.
    Ask,
}

/// How the image window opens `row`: by the extension of its file; none for a row without a file.
pub fn image_open(row: &RowDto) -> Option<ImageOpen> {
    // A row without a file has nothing to open
    if row.item.file_path.is_empty() {
        return None;
    }
    let name = base_name(&row.item.file_path);
    // Pictures are shown, text and video opened, the rest confirmed
    if sx_uploaders::file_types::is_image_file_name(name) {
        Some(ImageOpen::Viewer)
    } else if sx_uploaders::file_types::is_text_file_name(name)
        || sx_uploaders::file_types::is_video_file_name(name)
    {
        Some(ImageOpen::Open)
    } else {
        Some(ImageOpen::Ask)
    }
}

/// The image history window's own settings (`ImageHistorySettings`), read from the stored group.
#[derive(Clone, Debug, PartialEq)]
pub struct ImageSettings {
    /// Tile picture width in points.
    pub width: f64,
    /// Tile picture height in points.
    pub height: f64,
    /// Where the file name sits on a tile: `None`, `Top` or `Bottom`.
    pub header: String,
    /// Tiles per batch; 0 shows them all.
    pub batch: f64,
    /// Load the next batch near the end of the grid.
    pub autoload: bool,
    /// Hide rows whose file is missing.
    pub hide_missing: bool,
    /// Show picture and video files only.
    pub image_only: bool,
}

impl ImageSettings {
    /// The settings of the stored group; a missing member has the original's default (250 x 150, `Top`, 500, load on,
    /// hide off, images only on).
    pub fn from_value(group: &serde_json::Value) -> Self {
        let flag = |key: &str, default: bool| {
            group
                .get(key)
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(default)
        };
        let (width, height) = thumbnail_size(group.get("ThumbnailSize"));
        Self {
            width,
            height,
            header: group
                .get("ThumbnailHeaderPosition")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("Top")
                .to_owned(),
            batch: group
                .get("MaxItemCount")
                .and_then(serde_json::Value::as_f64)
                .unwrap_or(500.0),
            autoload: flag("AutoLoadMoreItems", true),
            hide_missing: flag("FilterMissingFiles", false),
            image_only: flag("ImageOnly", true),
        }
    }
}

/// The stored tile size: `{Width, Height}` or the text `"w, h"` of positive whole numbers, else 250 x 150 (`readDrawingSize`).
fn thumbnail_size(stored: Option<&serde_json::Value>) -> (f64, f64) {
    const DEFAULT: (f64, f64) = (250.0, 150.0);
    // Either stored form gives the pair; anything else gives none
    let pair = match stored {
        // The object form, in either casing
        Some(serde_json::Value::Object(o)) => {
            let side = |a: &str, b: &str| o.get(a).or_else(|| o.get(b)).and_then(serde_json::Value::as_f64);
            side("Width", "width").zip(side("Height", "height"))
        }
        // The text form `250, 150`
        Some(serde_json::Value::String(text)) => text
            .split_once(',')
            .and_then(|(w, h)| w.trim().parse::<f64>().ok().zip(h.trim().parse::<f64>().ok())),
        _ => None,
    };
    // Zero or negative sides are ignored
    pair.filter(|(w, h)| *w > 0.0 && *h > 0.0).unwrap_or(DEFAULT)
}

/// The text a size is stored as (`drawingPairText`): `320, 200`.
pub fn size_text(width: f64, height: f64) -> String {
    format!("{}, {}", width.round(), height.round())
}

/// The edit-item overlay's fields while it is open (`HistoryItemEditOverlay`): every field of the row as text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditDraft {
    /// Database id of the row.
    pub id: i64,
    /// The stored date, kept as it is (it cannot be edited).
    pub date_time: String,
    /// File name.
    pub file_name: String,
    /// File path.
    pub file_path: String,
    /// Item type (`Image`, `Text`, `File`, `URL`).
    pub item_type: String,
    /// Upload host.
    pub host: String,
    /// Result URL.
    pub url: String,
    /// Thumbnail URL.
    pub thumbnail_url: String,
    /// Deletion URL.
    pub deletion_url: String,
    /// Shortened URL.
    pub short_url: String,
    /// The tags as `key=value` lines.
    pub tags: String,
}

impl EditDraft {
    /// The draft of `row`.
    pub fn of(row: &RowDto) -> Self {
        let i = &row.item;
        Self {
            id: row.id,
            date_time: i.date_time.clone(),
            file_name: i.file_name.clone(),
            file_path: i.file_path.clone(),
            item_type: i.item_type.clone(),
            host: i.host.clone(),
            url: i.url.clone(),
            thumbnail_url: i.thumbnail_url.clone(),
            deletion_url: i.deletion_url.clone(),
            short_url: i.short_url.clone(),
            tags: tags_to_text(&i.tags),
        }
    }

    /// The row the draft stands for: the date and id stay as stored, the tags text becomes pairs again.
    pub fn item(&self) -> crate::model::ItemDto {
        crate::model::ItemDto {
            file_name: self.file_name.clone(),
            file_path: self.file_path.clone(),
            date_time: self.date_time.clone(),
            item_type: self.item_type.clone(),
            host: self.host.clone(),
            url: self.url.clone(),
            thumbnail_url: self.thumbnail_url.clone(),
            deletion_url: self.deletion_url.clone(),
            short_url: self.short_url.clone(),
            tags: tags_from_text(&self.tags),
        }
    }
}

/// The import overlay's inputs while it is open (`HistoryImportOverlay`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportDraft {
    /// The folder to import.
    pub folder: String,
    /// Only picture files (starts from the window's setting).
    pub only_images: bool,
    /// Skip files already in the history (on by default).
    pub skip_duplicates: bool,
    /// The store's change counter when Import was pressed; the status waits for it to move.
    pub started_at: Option<u64>,
    /// The folder picker answers this overlay took already.
    pub seen_browse: u64,
}

impl ImportDraft {
    /// A fresh overlay: no folder, duplicates skipped.
    pub fn new(only_images: bool, seen_browse: u64) -> Self {
        Self {
            folder: String::new(),
            only_images,
            skip_duplicates: true,
            started_at: None,
            seen_browse,
        }
    }
}

/// The import status line, from the store: none before a run, "Importing" until the store's counter moved, then the
/// outcome (a folder that cannot be read counts as missing).
pub fn import_status(
    started_at: Option<u64>,
    changes: u64,
    op: Option<&str>,
    failed: bool,
    count: usize,
) -> Option<ImportStatus> {
    // Idle shows no status line
    let started = started_at?;
    // The counter has not moved: the job is still running (or an older outcome is on screen)
    if changes == started || op != Some("import") {
        return Some(ImportStatus::Working);
    }
    // A failed walk means the folder is not there
    if failed {
        return Some(ImportStatus::Missing);
    }
    Some(ImportStatus::Done(count))
}

/// Whether Import can be pressed: a folder is typed and no run is going.
pub fn can_import(draft: &ImportDraft, status: Option<ImportStatus>) -> bool {
    !draft.folder.trim().is_empty() && status != Some(ImportStatus::Working)
}

/// The translation key of the settings overlay's title: the image window has its own.
pub fn settings_title_key(image: bool) -> &'static str {
    // One title per window
    if image {
        "hist.settings.image-title"
    } else {
        "hist.settings.title"
    }
}

/// What the import status line says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportStatus {
    /// The import runs.
    Working,
    /// The folder does not exist.
    Missing,
    /// This many files were imported.
    Done(usize),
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

/// What the icon column of the list shows for a row (`historyTypeIcon` of the TS window).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    /// A picture.
    Picture,
    /// A text.
    Text,
    /// A shortened or plain URL.
    Link,
    /// Any other file.
    File,
}

/// The kind of a row by its stored type: pictures, texts and URLs have their own glyph, anything else is a file.
pub fn row_kind(row: &RowDto) -> RowKind {
    // The stored type names the kind; an unknown one is a plain file
    match row.item.item_type.as_str() {
        "Image" => RowKind::Picture,
        "Text" => RowKind::Text,
        "URL" => RowKind::Link,
        _ => RowKind::File,
    }
}

/// The title of the OS window: the app name and the heading with the item count (`ShareX - History (12 items)`).
pub fn window_title(app: &str, heading: &str) -> String {
    format!("{app} - {heading}")
}

/// How the tile's pieces stack: where the header sits relative to the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeaderAt {
    /// No header band.
    None,
    /// Above the picture.
    Top,
    /// Under the picture.
    Bottom,
}

impl HeaderAt {
    /// The position named by the stored setting (`None`, `Top` or `Bottom`); anything else is the default, the top.
    pub fn of(setting: &str) -> Self {
        // The three stored names; an unknown one falls back to the original's default
        match setting {
            "None" => Self::None,
            "Bottom" => Self::Bottom,
            _ => Self::Top,
        }
    }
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
