//! The macOS backends of the R5-02 / R5-03 platform traits and the OCR engine of D5: displays, screen capture, cursor,
//! wallpaper, windows, input synthesis, the global mouse hook, media devices, permissions, the clipboard, OCR (Apple
//! Vision), the ONNX runtime and system audio (ScreenCaptureKit). One unit type, [`MacPlatform`], implements them all.
//!
//! Original: `ShareX.ScreenCaptureLib` + `HelpersLib` native calls (Windows only). ADR 0008: CoreGraphics is the
//! capture backend; `unsafe` is confined to this folder and each block says why it is sound.

mod capture;
mod clipboard;
mod cursor;
mod displays;
pub mod dock_menu;
mod hooks;
mod input;
mod media;
mod ml;
mod ocr;
mod permissions;
pub mod plist;
mod screen_stream;
pub(super) mod sound_output;
mod support;
mod system_audio;
#[cfg(all(test, feature = "native-tests"))]
mod tests;
mod time_zone;
mod wallpaper;
mod windows;

pub use time_zone::{local_utc_offset_minutes, uptime_ms};

/// The real macOS implementation of every trait of R5-02 and R5-03.
#[derive(Clone, Copy, Debug, Default)]
pub struct MacPlatform;
