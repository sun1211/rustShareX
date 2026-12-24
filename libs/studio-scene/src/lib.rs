//! One frame of a Studio video: the background, the recording in its frame and the layers over it. The preview and the export
//! draw with the same renderer, so a time looks the same in both.
//!
//! Original: none (deviation X19, plan v8 K-07). Spec: `Recordly-analysis.md` §3.3; the numbers are cited from `$RL`
//! `videoPlayback/layoutUtils.ts` and `lib/exporter/shadowProfile.ts` (clean-room, ADR 0025).
#![forbid(unsafe_code)]

mod camera;
mod caption_layout;
mod cursors;
mod layers;
mod layout;
mod render;

pub use camera::Shot;
pub use layers::annotations::AnnotationLayer;
pub use layers::captions::CaptionLayer;
pub use layers::cursor::CursorLayer;
pub use layers::webcam::WebcamLayer;
pub use layout::{SceneLayout, canvas_size};
pub use render::{Layer, SceneRenderer};

/// Width of the recording, or of the canvas, at which the sizes of cursor, annotations and webcam are pixels.
pub(crate) const REFERENCE_WIDTH: f64 = 1920.0;
