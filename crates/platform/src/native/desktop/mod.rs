//! R5-04 native desktop services: global hotkeys, tray and menus, secure store (Keychain / Credential Manager /
//! Secret Service). Original: `HotkeyManager`, `NotifyIcon`, DPAPI fields.

pub mod app_menus;
// macOS has its own over NSPasteboard
#[cfg(not(target_os = "macos"))]
pub mod clipboard;
pub mod hotkeys;
pub mod secure_store;
pub mod tray;

#[cfg(test)]
mod tests;

/// Carbon installs its handler on one application event target: two managers (also from two test threads) cannot
/// coexist in a process, so every test that creates `NativeHotkeys` holds this lock.
#[cfg(test)]
pub(crate) static HOTKEY_TESTS: std::sync::Mutex<()> = std::sync::Mutex::new(());
