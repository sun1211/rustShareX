//! Native implementations per OS. Until each native card lands (R4-12, R5-01..R5-08) the composition roots use
//! [`unsupported::Unsupported`], so the whole app builds and every call answers `Unsupported`.

pub mod common;
#[cfg(feature = "native-desktop")]
pub mod desktop;
pub mod frame;
// The allocation tracer of plan v6 card P3: a diagnostic build only, never a shipped one
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
pub mod macos;
#[cfg(feature = "alloc-trace")]
#[allow(unsafe_code)]
pub mod memory;
#[cfg(all(target_os = "macos", feature = "native-shell", feature = "native-desktop"))]
pub mod platform;
#[cfg(feature = "native-shell")]
pub mod shell;
pub mod system_audio;
pub mod unsupported;
