use thiserror::Error;

/// Why a metadata read stopped before it finished.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MetadataError {
    /// The caller raised the abort signal between two chunks.
    #[error("Metadata read was cancelled")]
    Cancelled,
}

/// Why a strip plan could not be made.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum StripError {
    /// The caller raised the abort signal between two chunks.
    #[error("Metadata strip was cancelled")]
    Cancelled,
    /// The file is damaged; the text is the message the user sees.
    #[error("{0}")]
    Invalid(&'static str),
    /// The container has no strip planner; the text names the extension.
    #[error("Metadata stripping is not supported for {0} files.")]
    Unsupported(String),
}
