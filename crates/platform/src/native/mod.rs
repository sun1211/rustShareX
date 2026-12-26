//! Native implementations per OS. Until each native card lands (R4-12, R5-01..R5-08) the composition roots use
//! [`unsupported::Unsupported`], so the whole app builds and every call answers `Unsupported`.

pub mod common;
#[cfg(feature = "native-desktop")]
pub mod desktop;
pub mod frame;
#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
pub mod macos;
// The large-block allocator (plan v6 card L4), the file mapper (card L6) and, in the diagnostic builds, the allocation
// tracer (card P3)
#[allow(unsafe_code)]
pub mod memory;
#[cfg(all(feature = "native-shell", feature = "native-desktop"))]
pub mod platform;
#[cfg(feature = "native-shell")]
pub mod shell;
pub mod system_audio;
// The offset of the local time zone (plan v6 card S1)
#[allow(unsafe_code)]
pub mod time_zone;
pub mod unsupported;
#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
pub mod windows;
