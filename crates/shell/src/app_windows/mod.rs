//! The About window and the start screen (plan R5-15); the debug log window lives in the `logs` feature.
//!
//! Original: `AboutForm`, `StartupForm`. Ported from: `$TS packages/ui-dom/src/app-windows/{about,start-screen}.tsx`. The
//! rules (copyright text, update panel states, startup row) are in [`model`]; [`about`] and [`start_screen`] draw.

pub mod about;
pub mod model;
mod parts;
pub mod start_screen;
