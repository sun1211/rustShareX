//! RS2 raster engine spike (R0-11): `skia-safe` and `tiny-skia` (+ `cosmic-text`) behind the same effect functions.

pub mod common;
pub mod effects;
#[cfg(feature = "skia")]
pub mod skia;
#[cfg(feature = "tiny")]
pub mod tiny;
