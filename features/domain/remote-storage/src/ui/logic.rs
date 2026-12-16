//! The decisions of the browser window, kept out of the drawing code: which menu entries a row allows, how a header click
//! sorts, where Up goes, whether a name is usable, which delete wording applies and what the status bar says.
//!
//! Original: `RemoteStorageBrowserViewModel`. Ported from: `$TS packages/ui-dom/src/tools/remote-storage/*`.

use crate::model::{BrowserColumn, RemoteItem, format_size, parent_folder, summary_of};
use sx_ui_kit::icons::Icon;

/// What the context menu can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Save the file to a local path.
    Download,
    /// Send a local file into the folder.
    Upload,
    /// Make a folder in the folder shown.
    CreateFolder,
    /// Give the item another name.
    Rename,
    /// Remove the item.
    Delete,
    /// Show the file in the browser.
    View,
    /// Open the file's address.
    OpenUrl,
    /// Put the file's address on the clipboard.
    CopyUrl,
}

impl Action {
    /// The id part of the entry's widget id.
    pub fn id(self) -> &'static str {
        // One id per entry
        match self {
            Self::Download => "download",
            Self::Upload => "upload",
            Self::CreateFolder => "create",
            Self::Rename => "rename",
            Self::Delete => "delete",
            Self::View => "view",
            Self::OpenUrl => "open-url",
            Self::CopyUrl => "copy-url",
        }
    }

    /// The translation key of the entry's text.
    pub fn label_key(self) -> &'static str {
        // One key per entry
        match self {
            Self::Download => "rs-menu-download",
            Self::Upload => "rs-menu-upload",
            Self::CreateFolder => "rs-menu-create",
            Self::Rename => "rs-menu-rename",
            Self::Delete => "rs-menu-delete",
            Self::View => "rs-menu-view",
            Self::OpenUrl => "rs-menu-open-url",
            Self::CopyUrl => "rs-menu-copy-url",
        }
    }

    /// Entries of one group sit together; a divider goes between groups.
    pub fn group(self) -> u8 {
        // Transfer entries, then edits, then the address entries
        match self {
            Self::Download | Self::Upload | Self::CreateFolder => 0,
            Self::Rename | Self::Delete => 1,
            Self::View | Self::OpenUrl | Self::CopyUrl => 2,
        }
    }
}

/// Extensions of the pictures View can open (`$TS` `IMAGE_EXTENSIONS`).
const IMAGE_EXTENSIONS: [&str; 6] = ["png", "jpg", "jpeg", "gif", "bmp", "webp"];

/// Whether `item` is a picture: a file whose last extension is one of [`IMAGE_EXTENSIONS`] (`$TS` `isImageName`).
fn is_image(item: &RemoteItem) -> bool {
    // A folder is never a picture, whatever its name ends with
    if item.is_directory {
        return false;
    }
    // The text after the last dot, compared without regard to case; a name without a dot has no extension
    item.name
        .rsplit_once('.')
        .is_some_and(|(_, extension)| IMAGE_EXTENSIONS.contains(&extension.to_lowercase().as_str()))
}

/// The glyph of a row (`$TS` `getItemIcon`): a folder, a picture by its name, or any other file.
#[must_use]
pub fn get_item_icon(item: &RemoteItem) -> Icon {
    // A folder first: its name may end like a picture's
    match (item.is_directory, is_image(item)) {
        (true, _) => Icon::Folder,
        (false, true) => Icon::Image,
        (false, false) => Icon::File,
    }
}

/// Whether the menu entry `action` works on `item` (`None` is the empty area): View opens pictures only, the other
/// entries `actions_for` lists always work (`$TS` `renderMenu`).
pub fn is_enabled(action: Action, item: Option<&RemoteItem>) -> bool {
    // One rule per entry that has a condition
    match action {
        Action::View => item.is_some_and(is_image),
        Action::Download
        | Action::Upload
        | Action::CreateFolder
        | Action::Rename
        | Action::Delete
        | Action::OpenUrl
        | Action::CopyUrl => true,
    }
}

/// The menu entries of a click on `item` (`None` is the empty area).
pub fn actions_for(item: Option<&RemoteItem>) -> Vec<Action> {
    // The empty area only adds things
    let Some(item) = item else {
        return vec![Action::Upload, Action::CreateFolder];
    };
    // A folder has no file to download and no address to open
    if item.is_directory {
        return vec![
            Action::Upload,
            Action::CreateFolder,
            Action::Rename,
            Action::Delete,
        ];
    }
    vec![
        Action::Download,
        Action::Upload,
        Action::CreateFolder,
        Action::Rename,
        Action::Delete,
        Action::View,
        Action::OpenUrl,
        Action::CopyUrl,
    ]
}

/// The sort after a click on a header: the same column flips, another column starts ascending.
pub fn next_sort(current: (BrowserColumn, bool), clicked: BrowserColumn) -> (BrowserColumn, bool) {
    // A second click on the sorted column reverses it
    if current.0 == clicked {
        (clicked, !current.1)
    } else {
        (clicked, true)
    }
}

/// Whether Up has somewhere to go: not above the provider's root and never above the server root.
pub fn can_go_up(root: &str, path: &str) -> bool {
    let trimmed = |p: &str| p.trim_end_matches('/').to_owned();
    // The root of the account, or the root of the server, has nothing above
    !(trimmed(path) == trimmed(root) || path.is_empty() || path == "/")
}

/// The folder above `path`, never above the provider's root.
pub fn up_path(root: &str, path: &str) -> String {
    // Already at the top: stay
    if !can_go_up(root, path) {
        return path.to_owned();
    }
    parent_folder(path)
}

/// Why a name cannot be used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NameError {
    /// Nothing was typed.
    Empty,
    /// The name has a slash.
    Slash,
    /// An item of that name is already in the folder.
    Exists,
}

/// The name to use, trimmed, or why it cannot be used.
pub fn valid_name(name: &str, items: &[RemoteItem]) -> Result<String, NameError> {
    let name = name.trim();
    // A blank name makes nothing
    if name.is_empty() {
        return Err(NameError::Empty);
    }
    // A slash would name a deeper path
    if name.contains('/') {
        return Err(NameError::Slash);
    }
    // Names compare without regard to case, as the listing sorts
    if items.iter().any(|i| i.name.to_lowercase() == name.to_lowercase()) {
        return Err(NameError::Exists);
    }
    Ok(name.to_owned())
}

/// The translation key of the delete question.
pub fn delete_key(item: &RemoteItem, not_empty: Option<bool>) -> &'static str {
    // A file is asked about plainly
    if !item.is_directory {
        return "rs-delete-file";
    }
    // A folder that holds something warns that its content goes too
    if not_empty == Some(true) {
        "rs-delete-folder-full"
    } else {
        "rs-delete-folder"
    }
}

/// What the status bar says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    /// A call is running.
    Loading,
    /// The last call failed, with the server's text.
    Error(String),
    /// The result of the last action.
    Note(String),
    /// The counts of the folder shown.
    Summary {
        /// Files listed.
        files: usize,
        /// Folders listed.
        folders: usize,
        /// Their total size as text.
        total: String,
    },
}

/// The status bar's content: a running call first, then a failure, then the last action, then the counts.
pub fn status_of(busy: bool, error: Option<&str>, note: Option<&str>, items: &[RemoteItem]) -> Status {
    // Each state hides the ones after it
    if busy {
        return Status::Loading;
    }
    // A running call hides every other text
    if let Some(text) = error {
        return Status::Error(text.to_owned()); // nothing else shows while a call runs
    }
    // A failure is shown before a note
    if let Some(text) = note {
        return Status::Note(text.to_owned()); // the server's text wins
    }
    let s = summary_of(items);
    Status::Summary {
        files: s.files,
        folders: s.folders,
        total: format_size(s.total_bytes),
    }
}

/// The modification time as `YYYY-MM-DD HH:MM` (UTC), or nothing when the server gave none.
pub fn date_text(ms: Option<u64>) -> String {
    // The date is computed by hand: no date crate is needed for one column
    // A server that gave no time leaves the cell empty
    let Some(ms) = ms else {
        return String::new(); // no date to show
    };
    let secs = i64::try_from(ms / 1000).unwrap_or(0);
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Civil date from days since 1970-01-01 (Hinnant's days-to-civil)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    // January and February belong to the previous civil year in this scheme
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}",
        rest / 3600,
        rest % 3600 / 60
    )
}
