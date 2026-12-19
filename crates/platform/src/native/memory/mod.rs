//! Memory: the large-block allocator of plan v6 card L4, the file mapper of card L6 and, in the diagnostic builds only, the
//! allocation tracer of card P3 (never part of a shipped build). `threads` lists the names of the process's threads (card C4).

#[cfg(target_os = "macos")]
pub mod large;
#[cfg(feature = "file-map")]
pub mod map;
pub mod threads;
#[cfg(feature = "alloc-trace")]
pub mod trace;
