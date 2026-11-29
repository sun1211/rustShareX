//! The egui windows of printing (plan R9-07), behind the `ui` feature (convention §8): `*_model` (what the screen shows
//! and does), `*_render` (drawing, one `render_*` call per branch), `window` (the shell's window contents).

pub mod options_model;
pub mod options_render;
pub mod preview_model;
pub mod preview_render;
pub mod widgets;
pub mod window;

pub use window::{PrintOptionsWindow, PrintPreviewWindow};
