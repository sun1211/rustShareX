//! Native implementations per OS. Until each native card lands (R4-12, R5-01..R5-08) the composition roots use
//! [`unsupported::Unsupported`], so the whole app builds and every call answers `Unsupported`.

pub mod common;
#[cfg(feature = "native-desktop")]
pub mod desktop;
pub mod frame;
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
pub mod macos;
// The file mapper of plan v6 card L6 and, in the diagnostic builds, the allocation tracer of card P3
#[cfg(any(feature = "alloc-trace", feature = "file-map"))]
#[allow(unsafe_code)]
pub mod memory;
#[cfg(all(target_os = "macos", feature = "native-shell", feature = "native-desktop"))]
pub mod platform;
#[cfg(feature = "native-shell")]
pub mod shell;
pub mod system_audio;
pub mod unsupported;
