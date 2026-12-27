//! `Clipboard` on Linux and Windows through `arboard` (R5-03). macOS has its own over `NSPasteboard`.
//!
//! Original: `ClipboardHelpers` over `System.Windows.Forms.Clipboard`. On Linux the clipboard has no storage: the program that
//! copied answers whoever pastes, so the handle lives as long as the platform bundle and hands over when it is dropped.

use crate::clipboard::{Clipboard, ClipboardKind};
use crate::error::{PlatformError, PlatformResult};
use crate::native::common::png;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use sx_contracts::image::{EncodedImage, ImageFormat};

/// The system clipboard, opened on first use.
#[derive(Default)]
pub struct NativeClipboard {
    handle: Mutex<Option<arboard::Clipboard>>,
}

/// The error kind of the platform for one of `arboard`.
fn failed(error: &arboard::Error) -> PlatformError {
    PlatformError::Io(format!("clipboard: {error}"))
}

/// A picture for `arboard` from straight RGBA rows; a side of 0 or another number of bytes is `Invalid`.
fn picture(width: u32, height: u32, rgba: &[u8]) -> PlatformResult<arboard::ImageData<'_>> {
    let (width, height) = (width as usize, height as usize);
    let bytes = width.checked_mul(height).and_then(|pixels| pixels.checked_mul(4));
    // The library trusts the sizes, so they are checked here
    if width == 0 || height == 0 || bytes != Some(rgba.len()) {
        return Err(PlatformError::Invalid("the size does not fit the pixels".into()));
    }
    Ok(arboard::ImageData {
        width,
        height,
        bytes: rgba.into(),
    })
}

/// "Nothing of this kind" is an answer, not an error.
fn absent<T>(result: Result<T, arboard::Error>) -> PlatformResult<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(arboard::Error::ContentNotAvailable) => Ok(None),
        Err(e) => Err(failed(&e)),
    }
}

impl NativeClipboard {
    /// Runs `f` with the open clipboard.
    fn with<T>(
        &self,
        f: impl FnOnce(&mut arboard::Clipboard) -> Result<T, arboard::Error>,
    ) -> PlatformResult<Result<T, arboard::Error>> {
        // A poisoned lock still holds a usable handle
        let mut handle = self.handle.lock().unwrap_or_else(PoisonError::into_inner);
        // First use
        if handle.is_none() {
            *handle = Some(arboard::Clipboard::new().map_err(|e| failed(&e))?);
        }
        // Filled just above
        match handle.as_mut() {
            Some(open) => Ok(f(open)),
            None => Err(PlatformError::Io("clipboard: not open".into())),
        }
    }

    /// Runs a write, for which every error is one.
    fn write(
        &self,
        f: impl FnOnce(&mut arboard::Clipboard) -> Result<(), arboard::Error>,
    ) -> PlatformResult<()> {
        self.with(f)?.map_err(|e| failed(&e))
    }
}

impl Clipboard for NativeClipboard {
    fn supports(&self) -> Vec<ClipboardKind> {
        vec![
            ClipboardKind::Text,
            ClipboardKind::Image,
            ClipboardKind::Files,
            ClipboardKind::Html,
        ]
    }

    fn read_text(&self) -> PlatformResult<Option<String>> {
        absent(self.with(|c| c.get_text())?)
    }

    fn write_text(&self, text: &str) -> PlatformResult<()> {
        self.write(|c| c.set_text(text))
    }

    fn read_image(&self) -> PlatformResult<Option<EncodedImage>> {
        // No picture on the clipboard
        let Some(image) = absent(self.with(|c| c.get_image())?)? else {
            return Ok(None);
        };
        let side =
            |n: usize| u32::try_from(n).map_err(|_| PlatformError::Io("the picture is too large".into()));
        let bytes = png::encode(side(image.width)?, side(image.height)?, &image.bytes)?;
        Ok(Some(EncodedImage {
            bytes: bytes.into(),
            format: ImageFormat::Png,
        }))
    }

    fn write_image(&self, png: &[u8]) -> PlatformResult<()> {
        // Decoded first: bytes that are not a PNG must not empty the clipboard
        let image = png::decode(png)?;
        self.write_pixels(image.width, image.height, &image.data)
    }

    fn takes_pixels(&self) -> bool {
        true
    }

    fn write_pixels(&self, width: u32, height: u32, rgba: &[u8]) -> PlatformResult<()> {
        // Checked first: a wrong size must not empty the clipboard
        let image = picture(width, height, rgba)?;
        self.write(|c| c.set_image(image))
    }

    fn read_files(&self) -> PlatformResult<Vec<PathBuf>> {
        Ok(absent(self.with(|c| c.get().file_list())?)?.unwrap_or_default())
    }

    fn write_files(&self, paths: &[PathBuf]) -> PlatformResult<()> {
        // Nothing to copy is a caller bug, not an empty clipboard (that is `clear`)
        if paths.is_empty() {
            return Err(PlatformError::Invalid("no files to copy".into()));
        }
        // Relative paths mean different files to different readers
        if let Some(path) = paths.iter().find(|p| !p.is_absolute()) {
            return Err(PlatformError::Invalid(format!(
                "not an absolute path: {}",
                path.display()
            )));
        }
        self.write(|c| c.set().file_list(paths))
    }

    fn read_html(&self) -> PlatformResult<Option<String>> {
        absent(self.with(|c| c.get().html())?)
    }

    fn write_html(&self, html: &str) -> PlatformResult<()> {
        self.write(|c| c.set().html(html, None))
    }

    fn clear(&self) -> PlatformResult<()> {
        self.write(arboard::Clipboard::clear)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F-CLIPBOARD-CONTRACT] (PLAN-001 R3) a size that does not fit the pixels is refused before the clipboard is opened.
    #[test]
    fn pixels_of_a_wrong_size_are_invalid() {
        let clipboard = NativeClipboard::default();
        // Too few, too many, no width, no height, and a size whose product overflows
        for (width, height, bytes) in [
            (2, 1, 7),
            (2, 1, 9),
            (0, 1, 0),
            (1, 0, 0),
            (u32::MAX, u32::MAX, 4),
        ] {
            assert!(
                matches!(
                    clipboard.write_pixels(width, height, &vec![0; bytes]),
                    Err(PlatformError::Invalid(_))
                ),
                "{width}x{height} with {bytes} bytes"
            );
        }
        // The right size passes, with the pixels as they are
        let image = picture(1, 2, &[1, 2, 3, 4, 5, 6, 7, 8]).unwrap();
        assert_eq!((image.width, image.height), (1, 2));
        assert_eq!(&*image.bytes, [1, 2, 3, 4, 5, 6, 7, 8]);
    }
}
