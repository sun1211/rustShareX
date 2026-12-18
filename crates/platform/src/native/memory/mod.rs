//! Memory: the file mapper of plan v6 card L6 and, in the diagnostic builds only, the allocation tracer of card P3 (never
//! part of a shipped build).

#[cfg(feature = "file-map")]
pub mod map;
#[cfg(feature = "alloc-trace")]
pub mod trace;
