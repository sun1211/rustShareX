//! The one error type of the codecs: a typed reason, never a panic, for every encode, decode and parse failure.

use sx_raster::RasterError;
use thiserror::Error;

/// Why an encode or decode did not produce a result.
#[derive(Debug, PartialEq, Eq, Error)]
pub enum CodecError {
    /// The raster engine rejected a buffer (zero size, too large, wrong length).
    #[error("raster: {0}")]
    Raster(#[from] RasterError),
    /// The input bytes are not a valid file of the expected format (truncated, corrupt, wrong signature).
    #[error("invalid {format} data: {reason}")]
    Invalid {
        /// Format being read or written (`"gif"`, `"png"`, ...).
        format: &'static str,
        /// What was wrong.
        reason: &'static str,
    },
    /// The bytes are not in any format this crate can decode.
    #[error("unrecognised image format")]
    Unrecognised,
    /// A size, count or palette is outside what the format can express.
    #[error("{what} is out of range for {format}")]
    OutOfRange {
        /// Format being written.
        format: &'static str,
        /// The quantity that does not fit.
        what: &'static str,
    },
}

impl CodecError {
    /// Shorthand for [`CodecError::Invalid`].
    pub(crate) fn invalid(format: &'static str, reason: &'static str) -> Self {
        Self::Invalid { format, reason }
    }

    /// Shorthand for [`CodecError::OutOfRange`].
    pub(crate) fn out_of_range(format: &'static str, what: &'static str) -> Self {
        Self::OutOfRange { format, what }
    }
}
