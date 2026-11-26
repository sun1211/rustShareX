//! Errors of the name-pattern library.

/// Why a name pattern or clock could not be evaluated.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NameError {
    /// `%rf{file}` could not read its file and the parse is not a preview (the message of the reader).
    #[error("{0}")]
    FileRead(String),
    /// The instant is outside the calendar the clock can represent.
    #[error("instant outside the supported calendar range")]
    ClockOutOfRange,
}
