//! Native code shared by every OS: the network clients of R7-01, the updater of E4, the ONNX runtime and PNG files.

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
pub mod ml;
pub mod net;
#[cfg(any(target_os = "linux", feature = "native-desktop"))]
pub mod png;
pub mod updater;
