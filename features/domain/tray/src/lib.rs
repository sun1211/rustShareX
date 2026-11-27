//! The `tray` feature: tray and macOS Dock menu content (S-NEW-05, plan R5-09).
//!
//! Original: none for the Dock menu (new on macOS). Ported from: `$TS apps/desktop/src/main/app-menu-mac.ts`
//! (`buildDockMenuTemplate`). Only the Dock menu model is built so far; the application menu, the tray host wiring and
//! the click routing glue are the remaining pieces of the card.
#![forbid(unsafe_code)]

pub mod dock;
