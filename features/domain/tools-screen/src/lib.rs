//! The `tools-screen` feature: the colour pickers, the ruler and the mouse highlighter (plan R9-03), later the window
//! tools, clipboard viewer, monitor test and network monitor (R9-06).
//!
//! The colour maths live in `sx-color`, the token text in `sx-tokens`, the ruler and highlighter maths in
//! `sx-tools-data`; this crate ties them to the clipboard, the frozen screen and the windows.

pub mod color;
pub mod highlighter;
pub mod host;
pub mod polling;
pub mod real;
pub mod ruler;
pub mod screen_picker;
pub mod system;

#[cfg(feature = "ui")]
pub mod ui;

/// The English text of the screen-tool windows.
pub const TOOLS_SCREEN_EN: &str = include_str!("../i18n/en.ftl");
