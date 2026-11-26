//! `Launcher`: open a URL or path with the OS, reveal a file in the file manager (architect §7.11).
//!
//! Original: `URLHelpers.OpenURL`, `FileHelpers.OpenFile`, `FileHelpers.OpenFolderWithFile`.

use crate::error::PlatformResult;
use std::path::Path;

/// Hands things to the OS shell. The OS decides the program; this app never builds a shell command line.
pub trait Launcher: Send + Sync {
    /// Opens a URL (`http`, `https`, `mailto`, …) in the default handler; a string without a scheme is `Invalid`.
    fn open_url(&self, url: &str) -> PlatformResult<()>;
    /// Opens a file or folder with its default application; `NotFound` when it does not exist.
    fn open_path(&self, path: &Path) -> PlatformResult<()>;
    /// Shows a file selected in the file manager.
    fn reveal(&self, path: &Path) -> PlatformResult<()>;
}
