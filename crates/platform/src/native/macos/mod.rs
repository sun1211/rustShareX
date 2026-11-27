//! The macOS backends of the R5-02 / R5-03 platform traits: displays, screen capture, cursor, wallpaper, windows,
//! input synthesis, permissions and the clipboard. One unit type, [`MacPlatform`], implements them all.
//!
//! Original: `ShareX.ScreenCaptureLib` + `HelpersLib` native calls (Windows only). ADR 0008: CoreGraphics is the
//! capture backend; `unsafe` is confined to this folder and each block says why it is sound.

mod capture;
mod clipboard;
mod cursor;
mod displays;
mod input;
mod permissions;
mod support;
#[cfg(all(test, feature = "native-tests"))]
mod tests;
mod wallpaper;
mod windows;

/// The real macOS implementation of every trait of R5-02 and R5-03.
#[derive(Clone, Copy, Debug, Default)]
pub struct MacPlatform;
