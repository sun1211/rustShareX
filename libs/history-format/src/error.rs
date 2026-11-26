//! Errors of the history readers.

use thiserror::Error;

/// Why a history file or row could not be read.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum HistoryError {
    /// `History.json` is not a sequence of JSON objects.
    #[error("History.json is malformed: {0}")]
    Json(String),
    /// `History.xml` is not well-formed XML.
    #[error("History.xml is malformed: {0}")]
    Xml(String),
}
