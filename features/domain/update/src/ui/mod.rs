//! The egui window of the update question (plan E4, S-COM-08), behind the `ui` feature (convention §8): `model` (what
//! the screen shows), `render` (drawing, one `render_*` call per branch), `window` (the shell's window content).

pub mod model;
pub mod render;
pub mod window;

pub use window::UpdateWindow;
