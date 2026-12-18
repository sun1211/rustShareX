//! `NativeFileMapper`: a read-only memory map of a whole file (plan v6 card L6).
//!
//! Original: none (the app read the system font into a `Vec`). The pages of a mapped file are file-backed and clean, so
//! the OS counts them in the resident size but not in the footprint, and drops them under memory pressure.

use crate::error::{PlatformError, PlatformResult};
use crate::fs::{FileMapper, MappedFile};
use memmap2::Mmap;
use std::fs::File;
use std::io;
use std::path::Path;
use std::sync::Arc;

/// Maps files with `mmap`; the view is unmapped when the last [`MappedFile`] handle is dropped.
#[derive(Clone, Copy, Debug, Default)]
pub struct NativeFileMapper;

impl FileMapper for NativeFileMapper {
    fn map(&self, path: &Path) -> PlatformResult<MappedFile> {
        let subject = path.display().to_string();
        // A missing file is `NotFound`; any other failure keeps the OS message
        let file = File::open(path).map_err(|error| to_platform(&error, &subject))?;
        // An empty file maps to an empty view (the map crate handles the zero length)
        // SAFETY: the view is read-only and private. The one way to break it is another process shrinking or rewriting
        // the file while it is mapped (a read past the new end is a bus error); the trait asks callers to map only files
        // nobody writes, and the only file the app maps is a system font on the sealed system volume.
        let map = unsafe { Mmap::map(&file) }.map_err(|error| to_platform(&error, &subject))?;
        Ok(Arc::new(map))
    }
}

/// The platform error of a failed open, stat or map: `NotFound` by kind, the OS message otherwise.
fn to_platform(error: &io::Error, subject: &str) -> PlatformError {
    // Only "absent" has its own variant; the rest keeps the OS text
    if error.kind() == io::ErrorKind::NotFound {
        PlatformError::NotFound(subject.to_owned())
    } else {
        PlatformError::Io(format!("{subject}: {error}"))
    }
}
