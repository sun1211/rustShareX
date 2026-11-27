//! What each dialog remembers between frames (the edits not yet answered).

use super::logic::{flag_set, split_extension, window_after_upload_flags};
use super::model::{AfterCaptureView, BeforeUploadView, EffectsView, FileExistsView};
use sx_contracts::flags::{AFTER_CAPTURE_NAMES, AFTER_UPLOAD_NAMES};

/// The after-capture window's edits.
#[derive(Clone, Debug)]
pub struct AfterCaptureState {
    /// The file name without extension.
    pub name: String,
    /// The extension with its dot.
    pub extension: String,
    /// One switch per after-capture flag, in bit order.
    pub capture: Vec<bool>,
    /// One switch per after-upload flag, in bit order.
    pub upload: Vec<bool>,
    /// The selected tab.
    pub tab: usize,
    /// The destination radio selected.
    pub destination: usize,
    /// The destination radio at the start.
    pub initial_destination: usize,
}

impl AfterCaptureState {
    /// The state a freshly opened window starts in.
    pub fn new(view: &AfterCaptureView) -> Self {
        let (name, extension) = split_extension(&view.file_name);
        // The radio of the current destination, else the first
        let initial = view
            .current_destination
            .as_ref()
            .and_then(|c| view.destinations.iter().position(|d| &d.id == c))
            .unwrap_or(0);
        Self {
            name,
            extension,
            capture: flag_set(&view.after_capture, &AFTER_CAPTURE_NAMES),
            upload: flag_set(&view.after_upload, &window_upload_names()),
            tab: 0,
            destination: initial,
            initial_destination: initial,
        }
    }
}

/// The after-upload flag names in bit order.
fn window_upload_names() -> Vec<&'static str> {
    window_after_upload_flags().to_vec()
}

/// Keeps the compiler honest that the upload list is the full set.
const _: () = assert!(AFTER_UPLOAD_NAMES.len() == 6);

/// The file-exists window's edit.
#[derive(Clone, Debug)]
pub struct FileExistsState {
    /// The new file name without extension.
    pub name: String,
}

impl FileExistsState {
    /// Starts with the taken name.
    pub fn new(view: &FileExistsView) -> Self {
        Self {
            name: view.stem.clone(),
        }
    }
}

/// The selected preset of the effects choice.
#[derive(Clone, Debug)]
pub struct EffectsState {
    /// The selected index.
    pub selected: usize,
}

impl EffectsState {
    /// Starts on the view's preset.
    pub fn new(view: &EffectsView) -> Self {
        Self {
            selected: view.selected,
        }
    }
}

/// The selected destination of the before-upload window.
#[derive(Clone, Debug)]
pub struct BeforeUploadState {
    /// The selected destination radio.
    pub selected: usize,
}

impl BeforeUploadState {
    /// Starts on the current destination, else the first.
    pub fn new(view: &BeforeUploadView) -> Self {
        let selected = view
            .current
            .as_ref()
            .and_then(|c| view.destinations.iter().position(|d| &d.id == c))
            .unwrap_or(0);
        Self { selected }
    }
}

/// The "don't show again" box of the upload confirmations.
#[derive(Clone, Debug, Default)]
pub struct ConfirmState {
    /// The box is checked.
    pub dont_show: bool,
}
