//! L1 platform traits, their fakes and the native implementations (cards R1-10, R1-11 and R5-01..R5-04).
//!
//! Original: the Win32 calls spread over `ShareX.HelpersLib` and `ShareX.ScreenCaptureLib`.
//! Every trait is `Send + Sync` with blocking methods (architect §7.11). What an OS cannot do is
//! [`PlatformError::Unsupported`]; fakes live in [`fake`] and the generic contract suites in [`contract`], both
//! available under the `fake` feature.
#![forbid(unsafe_code)]

pub mod dialogs;
pub mod error;
pub mod fs;
pub mod integration;
pub mod launcher;
pub mod native;
pub mod permissions;
pub mod policy;
pub mod print;
pub mod process;
pub mod single_instance;
pub mod sound;
pub mod time;
pub mod tray;
pub mod updater;

#[cfg(any(test, feature = "fake"))]
pub mod contract;
#[cfg(any(test, feature = "fake"))]
pub mod fake;

pub use error::{PlatformError, PlatformResult};

#[cfg(test)]
mod tests;
