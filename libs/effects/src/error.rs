//! Errors of the effects framework.

use sx_raster::RasterError;
use sx_zip_safe::SxieError;

/// Everything the framework can refuse or fail at.
#[derive(Debug, thiserror::Error)]
pub enum EffectError {
    /// Two effects with one id (ignoring case) would make presets ambiguous.
    #[error("Duplicate image effect id \"{0}\"")]
    DuplicateId(String),
    /// The original throws `ArgumentOutOfRangeException` for an enum default that is not one of the options.
    #[error("Enum default \"{default}\" of \"{key}\" is not in the options list")]
    EnumDefaultMissing {
        /// The parameter key.
        key: String,
        /// The default that has no option.
        default: String,
    },
    /// An effect could not produce a picture.
    #[error("The effect failed: {0}")]
    Apply(String),
    /// The raster backend refused a buffer.
    #[error(transparent)]
    Raster(#[from] RasterError),
    /// The `.sxie` zip rules rejected the package.
    #[error(transparent)]
    Package(#[from] SxieError),
    /// `Config.json` of a package is not a preset document.
    #[error("The package configuration is not valid: {0}")]
    PackageConfig(String),
    /// A package without effects is ignored by the original.
    #[error("The package contains no image effects.")]
    NoEffects,
}
