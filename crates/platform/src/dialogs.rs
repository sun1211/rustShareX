//! `Dialogs`: native file, folder and colour pickers. UI layer only (architect §7.11, §8.1).
//!
//! Original: `OpenFileDialog`, `SaveFileDialog`, `FolderBrowserDialog`, `ColorDialog`.

use crate::error::PlatformResult;
use std::path::PathBuf;

/// What a file dialog shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileDialogOptions {
    /// Window title.
    pub title: String,
    /// Starting folder.
    pub directory: Option<PathBuf>,
    /// Allowed extensions without the dot; empty allows all.
    pub extensions: Vec<String>,
    /// Suggested name in a save dialog.
    pub file_name: Option<String>,
}

/// Native pickers; every `None` / empty answer means the user cancelled.
pub trait Dialogs: Send + Sync {
    /// Choose one or more existing files.
    fn open_files(&self, options: &FileDialogOptions) -> PlatformResult<Vec<PathBuf>>;
    /// Choose where to save.
    fn save_file(&self, options: &FileDialogOptions) -> PlatformResult<Option<PathBuf>>;
    /// Choose a folder.
    fn pick_folder(&self, options: &FileDialogOptions) -> PlatformResult<Option<PathBuf>>;
    /// Choose a colour (RGBA bytes), starting from `initial`.
    fn pick_color(&self, initial: [u8; 4]) -> PlatformResult<Option<[u8; 4]>>;
}
