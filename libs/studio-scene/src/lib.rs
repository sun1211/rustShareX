//! One frame of a Studio video: the background, the recording in its frame and the layers over it. The preview and the export
//! draw with the same renderer, so a time looks the same in both.
//!
//! Original: none (deviation X19, plan v8 K-07). Spec: `Recordly-analysis.md` §3.3; the numbers are cited from `$RL`
//! `videoPlayback/layoutUtils.ts` and `lib/exporter/shadowProfile.ts` (clean-room, ADR 0025).
#![forbid(unsafe_code)]

mod layout;
mod render;

pub use layout::{SceneLayout, canvas_size};
pub use render::{Layer, SceneRenderer};
