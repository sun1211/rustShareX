//! `Clipboard`: text, image, files and HTML (architect §7.11).
//!
//! Original: `ClipboardHelpers` over `System.Windows.Forms.Clipboard`.
//! Ported from: `$TS packages/core/src/interfaces/system.ts` (`Clipboard`).

use crate::error::{PlatformError, PlatformResult};
use std::path::PathBuf;
use sx_contracts::image::EncodedImage;

/// A kind of clipboard content.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClipboardKind {
    /// Plain text.
    Text,
    /// A picture.
    Image,
    /// File paths.
    Files,
    /// HTML.
    Html,
}

/// The system clipboard. A write of one kind replaces whatever the clipboard held, whatever its kind.
pub trait Clipboard: Send + Sync {
    /// Kinds this clipboard can hold.
    fn supports(&self) -> Vec<ClipboardKind>;
    /// The text, `None` when the clipboard holds none.
    fn read_text(&self) -> PlatformResult<Option<String>>;
    /// Replaces the clipboard with `text`.
    fn write_text(&self, text: &str) -> PlatformResult<()>;
    /// The picture, `None` when the clipboard holds none.
    fn read_image(&self) -> PlatformResult<Option<EncodedImage>>;
    /// Replaces the clipboard with a PNG; bytes that are not a PNG are `Invalid`.
    fn write_image(&self, png: &[u8]) -> PlatformResult<()>;
    /// True when the system library behind this clipboard wants pixels: then [`Clipboard::write_pixels`] saves the caller the
    /// PNG that `write_image` would only decode again.
    fn takes_pixels(&self) -> bool {
        false
    }
    /// Replaces the clipboard with a picture of straight RGBA rows (`width * height * 4` bytes, else `Invalid`), for a
    /// clipboard whose system library wants pixels (needs [`Clipboard::takes_pixels`]).
    fn write_pixels(&self, _width: u32, _height: u32, _rgba: &[u8]) -> PlatformResult<()> {
        Err(PlatformError::Unsupported("clipboard.pixels"))
    }
    /// The file paths; empty when the clipboard holds none.
    fn read_files(&self) -> PlatformResult<Vec<PathBuf>>;
    /// Replaces the clipboard with file paths (needs [`ClipboardKind::Files`]).
    fn write_files(&self, paths: &[PathBuf]) -> PlatformResult<()>;
    /// The HTML, `None` when the clipboard holds none.
    fn read_html(&self) -> PlatformResult<Option<String>>;
    /// Replaces the clipboard with HTML (needs [`ClipboardKind::Html`]).
    fn write_html(&self, html: &str) -> PlatformResult<()>;
    /// Empties the clipboard (AutoClearClipboard, early-URL removal).
    fn clear(&self) -> PlatformResult<()>;
}
