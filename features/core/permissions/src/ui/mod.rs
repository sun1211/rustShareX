//! The permission windows: the onboarding window and the checklist list the settings page shows (plan R5-15).
//!
//! Original: none (macOS TCC is new). Ported from: `$TS packages/ui-dom/src/checklist/` and `onboarding.tsx`. The rules
//! (row order, tones, the spin, the restart offer) are in [`model`]; the lists are drawn by [`checklist`] and
//! [`onboarding`]; [`window`] and [`panel`] connect them to the shell and the settings window.

pub mod checklist;
pub mod model;
pub mod onboarding;
pub mod panel;
pub mod window;
