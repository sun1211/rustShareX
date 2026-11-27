//! The one error type of the image tools: a typed reason for every render, encode and decode failure, never a panic.

use crate::background_removal::MlError;
use sx_codecs::CodecError;
use sx_raster::RasterError;
use thiserror::Error;

/// Why a tool did not produce its result.
#[derive(Debug, PartialEq, Eq, Error)]
pub enum ToolError {
    /// The raster engine rejected a surface or draw call (zero size, too large, empty source).
    #[error("raster: {0}")]
    Raster(#[from] RasterError),
    /// An encoder failed.
    #[error("codec: {0}")]
    Codec(#[from] CodecError),
    /// A target size below 1 (the original throws).
    #[error("size {width}x{height} is not valid")]
    InvalidSize {
        /// Requested width.
        width: i64,
        /// Requested height.
        height: i64,
    },
    /// The input at this index is not a decodable picture.
    #[error("input {index} is not a valid image")]
    Input {
        /// Position in the input list.
        index: usize,
    },
    /// The tool needs more pictures than it got.
    #[error("too few images")]
    TooFewImages,
    /// An encoder outside the codecs failed.
    #[error("encode failed: {0}")]
    Encode(String),
    /// No icon size was selected.
    #[error("no icon size selected")]
    NoIconSize,
    /// An icon size outside the six standard ones.
    #[error("icon size {0} is not supported")]
    UnsupportedIconSize(u32),
    /// A model output that cannot become a mask.
    #[error("{0}")]
    Mask(&'static str),
    /// The model runtime failed.
    #[error("model: {0}")]
    Ml(#[from] MlError),
}
