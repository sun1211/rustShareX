//! The Windows backends of the R5-02 / R5-03 platform traits: displays, screen capture (GDI), cursor, wallpaper, windows,
//! input synthesis, the global mouse hook, permissions, OCR (`Windows.Media.Ocr`), DirectShow devices, system audio (WASAPI
//! loopback), the Recycle Bin, the colour dialog, printing and the local time zone. One unit type, [`WindowsPlatform`],
//! implements the traits; the clipboard and the ONNX runtime are shared with the other systems.
//!
//! Original: `ShareX.ScreenCaptureLib` + `HelpersLib` native calls. `unsafe` is confined to this folder and each block says
//! why it is sound. Every coordinate is a physical pixel of the virtual screen (`support::PhysicalCoords`).

mod capture;
mod color_dialog;
mod controller;
mod cursor;
mod displays;
mod hooks;
#[cfg(feature = "native-desktop")]
mod hotkey_thread;
mod input;
mod inspector;
mod media;
mod ml;
mod ocr;
mod permissions;
mod print;
mod screen_stream;
mod support;
mod system_audio;
#[cfg(all(test, feature = "native-tests"))]
mod tests;
mod time_zone;
mod trash;
mod wallpaper;

pub use color_dialog::pick_color;
#[cfg(feature = "native-desktop")]
pub use hotkey_thread::HotKeyThread;
pub use print::GdiPrinter;
pub use time_zone::local_utc_offset_minutes;
pub use trash::move_to_trash;

/// The real Windows implementation of every trait of R5-02 and R5-03.
#[derive(Clone, Copy, Debug, Default)]
pub struct WindowsPlatform;
