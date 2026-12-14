//! The data each dialog is drawn from, as the task's `payload.dialog` carries it, and the answers it gives.

use super::logic::Destination;
use serde::Deserialize;

/// A picture shown in a preview.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewImage {
    /// File path of the picture.
    pub path: String,
    /// Width in pixels, when known.
    #[serde(default)]
    pub width: Option<u32>,
    /// Height in pixels, when known.
    #[serde(default)]
    pub height: Option<u32>,
}

/// The after-capture window (S-PIPE-01).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AfterCaptureView {
    /// The capture, when it is a picture.
    #[serde(default)]
    pub image: Option<PreviewImage>,
    /// The generated file name with its extension.
    pub file_name: String,
    /// The after-capture flags, as text.
    pub after_capture: String,
    /// The after-upload flags, as text.
    pub after_upload: String,
    /// The upload destinations to pick from.
    #[serde(default)]
    pub destinations: Vec<Destination>,
    /// The destination in use.
    #[serde(default)]
    pub current_destination: Option<String>,
}

/// What Continue and Copy of the after-capture window return.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AfterCaptureAnswer {
    /// The (possibly edited) file name with its extension.
    pub file_name: String,
    /// The after-capture flags for this run.
    pub after_capture: String,
    /// The after-upload flags for this run.
    pub after_upload: String,
    /// The destination picked, only when it changed.
    pub destination: Option<String>,
}

/// The before-upload window (S-PIPE-02).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BeforeUploadView {
    /// The file about to be uploaded.
    pub file_name: String,
    /// The upload destinations to pick from.
    #[serde(default)]
    pub destinations: Vec<Destination>,
    /// The destination in use.
    #[serde(default)]
    pub current: Option<String>,
    /// A preview, when the file is a picture.
    #[serde(default)]
    pub image: Option<PreviewImage>,
}

/// The file-exists window (S-PIPE-04).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileExistsView {
    /// The path that is taken.
    pub path: String,
    /// The file name without extension.
    pub stem: String,
    /// The extension with its dot, or empty.
    pub extension: String,
    /// The name "Keep both files" would produce.
    pub unique_name: String,
}

/// What the file-exists window returns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileExistsChoice {
    /// Save under this new file name (with extension).
    Rename(String),
    /// Replace the existing file.
    Overwrite,
    /// Keep both: the step picks a free name.
    Unique,
}

/// The image effects choice.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct EffectsView {
    /// The preset names; an empty name is shown as its number.
    pub presets: Vec<String>,
    /// The preset selected at the start.
    pub selected: usize,
}

/// Which large-upload or multi-upload question is asked (S-PIPE-05/06).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum UploadConfirmKind {
    /// A file over the warning limit.
    LargeFile,
    /// Several files at once.
    MultiUpload,
}

/// The upload confirmation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UploadConfirmView {
    /// Which question.
    pub kind: UploadConfirmKind,
    /// The file size in bytes (large file).
    #[serde(default)]
    pub size_bytes: Option<u64>,
    /// The warning limit in MB (large file).
    #[serde(default)]
    pub limit_mb: Option<u64>,
    /// The number of files (multi upload).
    #[serde(default)]
    pub count: Option<u64>,
}
