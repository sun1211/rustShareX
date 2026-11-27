//! R5-04 native desktop services: global hotkeys, tray and menus, secure store (Keychain / Credential Manager /
//! Secret Service). Original: `HotkeyManager`, `NotifyIcon`, DPAPI fields.

pub mod hotkeys;
pub mod secure_store;
pub mod tray;

#[cfg(test)]
mod tests;
