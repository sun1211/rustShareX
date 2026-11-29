//! The error every platform call returns (architect §7.11, §11).
//!
//! Original: the `Win32Exception`/`IOException` handling spread over `ShareX.HelpersLib`. A platform call never
//! panics; what the OS cannot do is `Unsupported`, never a silent no-op.

/// Why a platform call failed.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PlatformError {
    /// This OS (or this build) has no implementation; the name says which capability.
    #[error("{0} is not supported on this platform")]
    Unsupported(&'static str),
    /// The user or the OS refused (screen recording, accessibility, …).
    #[error("permission denied: {0}")]
    Permission(String),
    /// The path, window, display, key or device does not exist.
    #[error("not found: {0}")]
    NotFound(String),
    /// The target exists and may not be replaced.
    #[error("already exists: {0}")]
    AlreadyExists(String),
    /// The OS reported an I/O failure; the text carries no user content beyond the OS message.
    #[error("I/O error: {0}")]
    Io(String),
    /// The request itself is malformed (empty program, bad URL, zero copies).
    #[error("invalid request: {0}")]
    Invalid(String),
    /// The caller's cancel token was set.
    #[error("cancelled")]
    Cancelled,
    /// A bounded wait ended with nothing to report (`Process::next_line`); the operation may be retried.
    #[error("timed out")]
    TimedOut,
}

/// Result of a platform call.
pub type PlatformResult<T> = Result<T, PlatformError>;
