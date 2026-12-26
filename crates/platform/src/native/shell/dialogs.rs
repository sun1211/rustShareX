//! `Dialogs`: native file, folder and colour pickers (`rfd`; the colour picker uses `osascript` on macOS).
//!
//! Original: `OpenFileDialog`, `SaveFileDialog`, `FolderBrowserDialog`, `ColorDialog`. The dialogs need a person, so
//! they are verified by hand; the option mapping and colour parsing are unit tested.

use crate::dialogs::{Dialogs, FileDialogOptions};
#[cfg(not(target_os = "windows"))]
use crate::error::PlatformError;
use crate::error::PlatformResult;
use std::path::PathBuf;

/// Pickers of the running desktop.
#[derive(Clone, Copy, Debug, Default)]
pub struct NativeDialogs;

/// Extensions as `rfd` wants them: no dot, no blanks, no empty entries.
pub fn clean_extensions(extensions: &[String]) -> Vec<String> {
    extensions
        .iter()
        .map(|e| e.trim().trim_start_matches('.').to_owned())
        .filter(|e| !e.is_empty())
        .collect()
}

/// The `rfd` dialog for `options`.
fn dialog(options: &FileDialogOptions) -> rfd::FileDialog {
    let mut dialog = rfd::FileDialog::new();
    // Optional parts are set only when given
    if !options.title.is_empty() {
        dialog = dialog.set_title(&options.title);
    }
    // The start folder and the suggested name are optional
    if let Some(dir) = &options.directory {
        dialog = dialog.set_directory(dir);
    }
    // The suggested name only matters for save dialogs
    if let Some(name) = &options.file_name {
        dialog = dialog.set_file_name(name);
    }
    let extensions = clean_extensions(&options.extensions);
    // No extensions means every file
    if !extensions.is_empty() {
        dialog = dialog.add_filter("Files", &extensions);
    }
    dialog
}

/// The colour of `osascript`'s `choose color` answer, `r, g, b` as 16-bit numbers.
pub fn parse_osascript_color(text: &str) -> Option<[u8; 4]> {
    let mut channels = [0u8; 3];
    let mut parts = text.trim().split(',');
    // Red, green, blue in order; a missing or non-numeric part is no colour
    for channel in &mut channels {
        let value: u32 = parts.next()?.trim().parse().ok()?;
        // 16-bit to 8-bit with rounding
        *channel = u8::try_from((value * 255 + 32767) / 65535).ok()?;
    }
    // Exactly three numbers
    if parts.next().is_some() {
        return None;
    }
    Some([channels[0], channels[1], channels[2], 255])
}

impl Dialogs for NativeDialogs {
    fn open_files(&self, options: &FileDialogOptions) -> PlatformResult<Vec<PathBuf>> {
        // Cancel is an empty list
        Ok(dialog(options).pick_files().unwrap_or_default())
    }

    fn save_file(&self, options: &FileDialogOptions) -> PlatformResult<Option<PathBuf>> {
        Ok(dialog(options).save_file())
    }

    fn pick_folder(&self, options: &FileDialogOptions) -> PlatformResult<Option<PathBuf>> {
        Ok(dialog(options).pick_folder())
    }

    #[cfg(target_os = "macos")]
    fn pick_color(&self, initial: [u8; 4]) -> PlatformResult<Option<[u8; 4]>> {
        let wide = |c: u8| u32::from(c) * 257;
        let script = format!(
            "choose color default color {{{}, {}, {}}}",
            wide(initial[0]),
            wide(initial[1]),
            wide(initial[2])
        );
        let output = std::process::Command::new("/usr/bin/osascript")
            .args(["-e", &script])
            .output()
            .map_err(|e| PlatformError::Io(format!("osascript: {e}")))?;
        // A non-zero exit is the user cancelling
        if !output.status.success() {
            return Ok(None);
        }
        Ok(parse_osascript_color(&String::from_utf8_lossy(&output.stdout)))
    }

    #[cfg(target_os = "windows")]
    fn pick_color(&self, initial: [u8; 4]) -> PlatformResult<Option<[u8; 4]>> {
        crate::native::windows::pick_color(initial)
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    fn pick_color(&self, _initial: [u8; 4]) -> PlatformResult<Option<[u8; 4]>> {
        Err(PlatformError::Unsupported("colour dialog"))
    }
}
