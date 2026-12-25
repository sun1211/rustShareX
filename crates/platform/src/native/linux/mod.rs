//! The Linux backends of the R5-02 / R5-03 platform traits on X11: displays, screen capture, cursor, wallpaper, windows,
//! input synthesis, the global mouse hook and permissions; and the media devices, system audio, OCR and ONNX
//! runtime of card D5. One unit type, [`LinuxPlatform`], implements them all.
//!
//! Original: `ShareX.ScreenCaptureLib` + `HelpersLib` native calls (Windows only). ADR 0008. X11 speaks physical pixels of one
//! virtual screen, which is what the traits speak, so nothing here converts coordinates;
//! a Wayland session gives displays and captures through [`wayland`].

mod capture;
mod cursor;
#[cfg(feature = "native-desktop")]
mod desktop_keys;
mod displays;
#[cfg(all(test, feature = "native-tests"))]
mod engine_tests;
mod hooks;
#[cfg(feature = "native-desktop")]
mod hotkeys;
mod input;
mod media;
mod ml;
mod ocr;
mod permissions;
mod screen_stream;
mod system_audio;
#[cfg(all(test, feature = "native-tests"))]
mod tests;
mod wallpaper;
mod wayland;
#[cfg(all(test, feature = "native-tests"))]
mod wayland_tests;
mod windows;
mod x11;

#[cfg(feature = "native-desktop")]
pub use desktop_keys::is_held as is_desktop_key;
#[cfg(feature = "native-desktop")]
pub use hotkeys::HotKeyThread;
pub use wayland::is_session as is_wayland;

/// The real Linux implementation of every trait of R5-02 and R5-03.
#[derive(Clone, Copy, Debug, Default)]
pub struct LinuxPlatform;
