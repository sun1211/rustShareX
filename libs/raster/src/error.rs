//! Errors of the raster wrapper.

/// Why a raster operation was refused or failed.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum RasterError {
    /// Width or height is zero.
    #[error("size {width}x{height} has no pixels")]
    ZeroSize {
        /// Requested width.
        width: u32,
        /// Requested height.
        height: u32,
    },
    /// Width, height or pixel count is beyond [`crate::MAX_DIMENSION`] / [`crate::MAX_PIXELS`].
    #[error("size {width}x{height} is too large")]
    TooLarge {
        /// Requested width.
        width: u32,
        /// Requested height.
        height: u32,
    },
    /// The pixel buffer length is not `width * height * 4`.
    #[error("pixel buffer holds {actual} bytes, {expected} needed")]
    BadBuffer {
        /// Bytes required for the declared size.
        expected: usize,
        /// Bytes supplied.
        actual: usize,
    },
    /// A number was NaN, infinite or beyond `f32` range.
    #[error("{0} is not a finite number")]
    NonFinite(&'static str),
    /// A value is outside what the operation accepts.
    #[error("invalid argument: {0}")]
    InvalidArgument(&'static str),
    /// The engine returned nothing (allocation or font parsing failure).
    #[error("raster engine failed: {0}")]
    Engine(&'static str),
}
