//! The slice of app settings other features read.

use serde::{Deserialize, Serialize};

/// App-wide settings every feature may read.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppConfigView {
    /// UI language tag (empty = automatic).
    pub language: String,
    /// Screenshots folder.
    pub screenshots_folder: String,
    /// True when the tray icon shows.
    pub show_tray: bool,
    /// The history window keeps its search text (`HistorySettings.RememberSearchText`).
    pub history_remember_search: bool,
    /// The stored history search text (`HistorySettings.SearchText`).
    pub history_search_text: String,
    /// The history window starts with only favourites (`HistorySettings.Favorites`).
    pub history_favorites: bool,
    /// The image history window keeps its search text (`ImageHistorySettings.RememberSearchText`).
    pub image_history_remember_search: bool,
    /// The stored image history search text (`ImageHistorySettings.SearchText`).
    pub image_history_search_text: String,
    /// The `ImageHistorySettings` group (thumbnail size, header, batch size and the switches), in the document's casing;
    /// `Null` until the settings load.
    #[serde(default)]
    pub image_history_settings: serde_json::Value,
    /// The members of the application document the menus and the main window read (`DisableUpload`,
    /// `DefaultTaskSettings.AfterCaptureJob`, `ThemeOptions`...), in the document's own casing; switches, names and
    /// numbers only. `Null` until the settings load.
    #[serde(default)]
    pub menu_settings: serde_json::Value,
    /// `DefaultTaskSettings.ToolsSettings.ImageCombinerOptions`, the one saved layout of the image combiner window and the
    /// task menu's combine, in the document's own casing (`Orientation`, `Alignment`, `Space`, `WrapAfter`,
    /// `AutoFillBackground`); `Null` until the settings load or when the document holds no such object.
    #[serde(default)]
    pub image_combiner_options: serde_json::Value,
    /// `DefaultTaskSettings.CaptureSettings.FFmpegOptions`, the saved options the screen recording options window opens on, in
    /// the document's own casing; `Null` until the settings load or when the document holds no such object. It holds the
    /// user's FFmpeg path, so it is not part of `state.inspect`.
    #[serde(skip)]
    pub ffmpeg_options: serde_json::Value,
}
