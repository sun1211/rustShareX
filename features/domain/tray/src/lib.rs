//! The `tray` feature: tray and macOS Dock menu content (S-NEW-05, plan R5-09).
//!
//! Original: none for the Dock menu (new on macOS). Ported from: `$TS apps/desktop/src/main/app-menu-mac.ts`
//! (`buildDockMenuTemplate`, `buildApplicationMenuTemplate`) and `tray-menu.ts` (`toTemplate`). It holds the Dock menu,
//! the application menu bar model and the mapping of a menu tree to tray rows; the desktop app hosts the tray itself.
#![forbid(unsafe_code)]

pub mod app_menu;
pub mod dock;
pub mod menu;
pub mod native_menus;

/// The English catalog; the host adds it to the translator under the feature name `tray`.
pub const TRAY_EN: &str = include_str!("../i18n/en.ftl");
