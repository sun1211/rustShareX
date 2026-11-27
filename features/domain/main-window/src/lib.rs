//! The `main-window` feature: the logic behind the main window (S-SHELL-01), plan R5-09.
//!
//! Original: `MainWindow` (selection, keyboard shortcuts, thumbnail tiles, theme toggle). Ported from:
//! `$TS packages/ui-dom/src/main-window/{selection,shortcuts,tiles,title-bar,main-window}.ts(x)`. Pure functions only;
//! the egui layout, the viewport registration and the controller are the remaining pieces of the card.
#![forbid(unsafe_code)]

pub mod selection;
pub mod shortcuts;
pub mod theme;
pub mod tiles;
