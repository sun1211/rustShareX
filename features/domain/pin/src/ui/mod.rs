//! The egui windows of pin to screen (S-PIN-01 start-up, S-PIN-02 pinned picture, S-PIN-03 options), behind the `ui`
//! feature (plan R6-06, convention §8).
//!
//! Original: `PinToScreenStartupForm`, `PinToScreenForm`, `PinToScreenOptionsForm`. Ported from:
//! `$TS packages/ui-dom/src/pin/*.tsx`. Order of the pieces: `model` (what a screen shows), `events` (input to
//! commands), `render` (drawing, one `render_*` call per branch), `window` (the shell's window contents).

pub mod events;
pub mod model;
pub mod render;
pub mod window;

pub use window::{PinOptionsWindow, PinStartupWindow, PinWindow};
