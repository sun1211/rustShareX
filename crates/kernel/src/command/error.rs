//! Command errors (architect §11).

use sx_contracts::message::Message;

/// Why a command did not run or failed.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum CommandError {
    /// No such command id.
    #[error("unknown command `{0}`")]
    Unknown(String),
    /// Params do not match the command's type.
    #[error("invalid params: {0}")]
    InvalidParams(String),
    /// The origin or a system policy refuses.
    #[error("forbidden")]
    Forbidden(Message),
    /// Destructive with running tasks or unsaved sessions; the caller must pass `force`.
    #[error("needs force")]
    NeedsForce,
    /// The target editor session is missing.
    #[error("no such document")]
    NoDocument,
    /// A precondition is not met; the UI greys the command out.
    #[error("disabled")]
    Disabled(Message),
    /// The behaviour failed (capture, upload, FFmpeg, permission); `detail` is already redacted.
    #[error("failed: {key}")]
    Failed {
        /// Translation key of the user text.
        key: String,
        /// Redacted detail for the log.
        detail: String,
    },
    /// A panic was caught; state was rolled back.
    #[error("internal error")]
    Internal,
}
