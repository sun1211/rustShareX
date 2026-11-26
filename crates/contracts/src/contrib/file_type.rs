//! A file type the app recognises.

/// What an extension means to the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    /// Raster image.
    Image,
    /// Text file.
    Text,
    /// Video file.
    Video,
    /// Anything else.
    Other,
}

/// Registers one file type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileType {
    /// Lower-case extension without the dot.
    pub extension: &'static str,
    /// Its kind.
    pub kind: FileKind,
}
