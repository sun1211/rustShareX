//! The errors of the engine.

use thiserror::Error;

/// A template, response or file problem; the text is what the user sees.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum SxcuError {
    /// The template or the item is wrong (unknown function, missing parameter, bad pattern).
    #[error("{0}")]
    Syntax(String),
    /// The response text is not valid JSON (the original's `JsonReaderException`).
    #[error("{0}")]
    JsonResponse(String),
    /// The file is not a readable `.sxcu` or is too old.
    #[error("{0}")]
    Unsupported(String),
}
