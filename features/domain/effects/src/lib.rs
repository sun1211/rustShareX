//! The `effects` feature: the image effects window (S-FX-01), the `.sxie` packager (S-FX-02) and the confirmation
//! (S-FX-03), plan R6-05.
//!
//! Original: `ImageEffectsForm` and `ImageEffectPackager`. Ported from: `$TS packages/ui-dom/src/image-effects/*` and
//! `packages/core/src/services/image-effects-service.ts`. The effects themselves are `sx_effects`; this crate is the
//! window's rules (`session`), the preset files (`service`, `store`), the machine behind the window (`host`) and, behind
//! the `ui` feature, the egui screens (`ui`).
#![forbid(unsafe_code)]

/// The English catalog; the host adds it to the translator under the feature name `effects`.
pub const EFFECTS_EN: &str = include_str!("../i18n/en.ftl");
#[cfg(feature = "ui")]
pub mod ui;

pub mod feature;
pub mod host;
pub mod service;
pub mod session;
pub mod store;

pub use feature::{Effects, EffectsWindowState};
