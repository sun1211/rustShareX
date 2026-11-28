//! The egui window of the image viewer (S-VIEW-01), behind the `ui` feature (plan R6-06, convention §8).
//!
//! Original: `ImageViewer`. Ported from: `$TS packages/ui-dom/src/image-viewer/image-viewer-window.tsx`.
//! Order of the pieces: `model` (what the screen shows), `events` (input to viewer inputs), `render` (drawing, one
//! `render_*` call per branch), `window` (the shell's window content and the texture upload).

pub mod events;
pub mod model;
pub mod render;
pub mod window;

pub use window::ViewerWindow;
