//! Errors of the settings library.

use sx_sharex_json::JsonError;
use thiserror::Error;

/// What can go wrong when reading or writing settings. Wrong-typed *values* are not errors: they are reported as
/// [`Issue`](crate::Issue)s and replaced by the default.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ConfigError {
    /// A class name that is not in the generated schema (a programming error).
    #[error("unknown settings class {0}")]
    UnknownClass(String),
    /// The text is not JSON (or is too large or too deep).
    #[error("settings text is not valid JSON: {0}")]
    Json(#[from] JsonError),
    /// The normalised tree does not fit the typed struct (a schema and struct mismatch, not a data error).
    #[error("settings do not fit the typed struct: {0}")]
    Typed(String),
}
