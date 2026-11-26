//! Errors of the reader, the writer and the serde bridge.

use thiserror::Error;

/// Why a JSON text was rejected.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum Syntax {
    /// A `/* … */` comment without its closing `*/`.
    #[error("unterminated comment")]
    UnterminatedComment,
    /// A string literal without its closing quote.
    #[error("unterminated string")]
    UnterminatedString,
    /// A backslash at the end of the input.
    #[error("unterminated escape")]
    UnterminatedEscape,
    /// `\u` not followed by four hex digits.
    #[error("bad \\u escape")]
    BadUnicodeEscape,
    /// The input ended where a value was expected.
    #[error("unexpected end of input")]
    EndOfInput,
    /// A character that cannot start a value.
    #[error("unexpected {0:?}")]
    UnexpectedChar(char),
    /// A property name was expected.
    #[error("expected property name")]
    ExpectedName,
    /// The colon between a name and its value is missing.
    #[error("expected ':'")]
    ExpectedColon,
    /// Neither a comma nor the closing bracket follows a member or item.
    #[error("expected ',' or closing bracket")]
    ExpectedCommaOrClose,
    /// Content after the top-level value.
    #[error("unexpected trailing content")]
    TrailingContent,
}

/// Errors of this crate.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum JsonError {
    /// Malformed text; `offset` is a byte offset into the input.
    #[error("Invalid JSON at offset {offset}: {syntax}")]
    Invalid {
        /// Byte offset of the problem.
        offset: usize,
        /// What is wrong.
        syntax: Syntax,
    },
    /// The text is longer than [`crate::MAX_FILE_BYTES`].
    #[error("JSON input of {len} bytes exceeds the {max} byte limit")]
    TooLarge {
        /// Input length in bytes.
        len: usize,
        /// The limit.
        max: usize,
    },
    /// Arrays or objects nest deeper than [`crate::MAX_DEPTH`].
    #[error("JSON nesting deeper than {max} levels")]
    TooDeep {
        /// The limit.
        max: usize,
    },
    /// A string is longer than [`crate::MAX_STRING_BYTES`].
    #[error("JSON string of {len} bytes exceeds the {max} byte limit")]
    StringTooLong {
        /// String length in bytes.
        len: usize,
        /// The limit.
        max: usize,
    },
    /// The serde bridge failed (a value does not fit the target type).
    #[error("JSON value does not match the target type: {0}")]
    Serde(String),
}
