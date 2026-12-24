//! L1 platform traits, their fakes and the native implementations (cards R1-10, R1-11 and R5-01..R5-04).
//!
//! Original: the Win32 calls spread over `ShareX.HelpersLib` and `ShareX.ScreenCaptureLib`.
//! Every trait is `Send + Sync` with blocking methods (architect §7.11). What an OS cannot do is
//! [`PlatformError::Unsupported`]; fakes live in [`fake`] and the generic contract suites in [`contract`], both
//! available under the `fake` feature.
// Only `native::macos` (and the other native OS modules) opt in to `unsafe`, each block with a SAFETY comment.
#![deny(unsafe_code)]

pub mod app_menus;
pub mod bundle;
pub mod capture;
pub mod clipboard;
pub mod cursor_shape;
pub mod dialogs;
pub mod displays;
pub mod error;
pub mod fs;
pub mod history_db;
pub mod input;
pub mod integration;
pub mod launcher;
pub mod media;
pub mod ml;
pub mod native;
pub mod net;
pub mod ocr;
pub mod permissions;
pub mod policy;
pub mod print;
pub mod process;
pub mod secure_store;
pub mod single_instance;
pub mod sound;
pub mod time;
pub mod tray;
pub mod updater;
pub mod windows;
pub mod with_cursor;

#[cfg(any(test, feature = "fake"))]
pub mod contract;
#[cfg(any(test, feature = "fake"))]
pub mod fake;

pub use error::{PlatformError, PlatformResult};

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_c17;
#[cfg(test)]
mod tests_r111;
#[cfg(test)]
mod tests_r802;
