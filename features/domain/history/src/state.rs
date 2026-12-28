//! Slices of the history feature. Rows and statistics hold user content, so they are skipped when the state is
//! inspected (convention §13); the inspect view shows counters only.

use crate::model::RowDto;
use serde::{Serialize, Serializer};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use sx_platform::fs::FileSystem;
use sx_platform::history_db::HistoryDb;
use sx_platform::net::HttpClient;

/// Most thumbnail statuses kept; a longer list is cleared first (the UI asks again for what it still shows).
pub const THUMBNAIL_CACHE_LIMIT: usize = 512;

/// The platform services the history jobs use. Jobs and effects do not receive the platform bundle yet, so the
/// composition root hands the pieces over when it builds the feature.
pub struct HistoryDeps {
    /// The history database; `None` in sandbox mode (no personal folder), which turns history off.
    pub db: Option<Arc<dyn HistoryDb>>,
    /// Files: delete, rename, folder walk, legacy files.
    pub fs: Arc<dyn FileSystem>,
    /// Deletion-URL requests.
    pub http: Arc<dyn HttpClient>,
    /// Opens a URL, a file or a folder for the item menu.
    pub launcher: Arc<dyn sx_platform::launcher::Launcher>,
    /// Receives the file, picture or text the item menu copies.
    pub clipboard: Arc<dyn sx_platform::clipboard::Clipboard>,
    /// The folder picker of the import overlay.
    pub dialogs: Arc<dyn sx_platform::dialogs::Dialogs>,
    /// The preview the last job made, until `history.preview_ready` puts it into the state.
    pub made_preview: Mutex<Option<Preview>>,
}

/// Holds [`HistoryDeps`] in a slice so a command can reach them (`Command::run` has no `self`). Never written.
#[derive(Clone)]
pub struct HistoryEnv(pub Arc<HistoryDeps>);

impl Serialize for HistoryEnv {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Only "is history on" is worth showing.
        serializer.serialize_bool(self.0.db.is_some())
    }
}

/// Whether a thumbnail source is readable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThumbStatus {
    /// The file exists; its size in bytes.
    Ready(u64),
    /// The file is missing or unreadable.
    Missing,
}

/// The small copy of the selected row's picture for the preview card.
#[derive(Clone)]
pub struct Preview {
    /// The file it was made from.
    pub path: String,
    /// The picture; `None` when the file holds none that can be read.
    pub picture: Option<Arc<sx_raster::RgbaImage>>,
}

impl std::fmt::Debug for Preview {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The path and the pixels are the user's own
        f.debug_struct("Preview")
            .field("shows", &self.picture.is_some())
            .finish_non_exhaustive()
    }
}

/// What the history windows show and what the feature last did.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryState {
    /// Counts every change (query result, edit, delete, import) so a window knows when to refresh.
    pub revision: u64,
    /// Counts the changes to the stored rows (add, edit, delete, import) but not query answers, so a window knows when its
    /// list is stale.
    pub changes: u64,
    /// The history window is asked to be open.
    pub history_open: bool,
    /// The image history window is asked to be open.
    pub image_open: bool,
    /// Counts the requests to open or close the history window, so the window follows each request once.
    pub history_seq: u64,
    /// Counts the requests to open or close the image history window.
    pub image_seq: u64,
    /// Rows added since start.
    pub added: u64,
    /// Id of the newest added row.
    pub last_added_row: Option<u64>,
    /// Generation of the newest query; an older answer is ignored.
    pub query_generation: u64,
    /// A query is running.
    pub loading: bool,
    /// Rows the last query matched before paging.
    pub total: usize,
    /// Rows in the current page.
    pub row_count: usize,
    /// Name of the last mutation (`delete`, `import`…).
    pub last_op: Option<String>,
    /// Rows or files the last mutation touched.
    pub last_count: usize,
    /// Translation key of the last failure, cleared by the next success.
    pub last_error: Option<String>,
    /// The last mutation failed. Unlike `last_error` a list query does not clear it, so a window that refreshes after the
    /// mutation still sees how it ended (the import status line).
    pub last_failed: bool,
    /// The current page (newest first).
    #[serde(skip)]
    pub rows: Vec<RowDto>,
    /// The last statistics text.
    #[serde(skip)]
    pub statistics: Option<String>,
    /// The folder the import overlay's Browse picked (a path: user content, so not inspected).
    #[serde(skip)]
    pub browsed_folder: Option<String>,
    /// Counts the answers of the folder picker, so the overlay takes each one once.
    pub browse_seq: u64,
    /// Thumbnail source status by file path.
    #[serde(skip)]
    pub thumbnails: BTreeMap<String, ThumbStatus>,
    /// The picture of the preview card; one at a time.
    #[serde(skip)]
    pub preview: Option<Preview>,
}
