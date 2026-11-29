//! The egui windows of OCR (S-TOOL-10) and its language packs (S-NEW-09), behind the `ui` feature (plan R9-01,
//! convention §8). Order of the pieces: `model` and `packs_model` (what the screens show and do), `render` and
//! `packs_render` (drawing, one `render_*` call per branch), `window` (the shell's window contents).

pub mod model;
pub mod packs_model;
pub mod packs_render;
pub mod render;
pub mod window;

pub use window::{OcrPacksWindow, OcrWindow};
