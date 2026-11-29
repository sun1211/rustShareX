//! The egui windows of the actions toolbar (plan R9-07), behind the `ui` feature (convention §8): `*_model` (what the
//! screen shows and does), `*_render` (drawing, one `render_*` call per branch), `window` (the shell's window contents).

pub mod editor_model;
pub mod editor_render;
pub mod quick_model;
pub mod quick_render;
pub mod strip_model;
pub mod strip_render;
pub mod widgets;
pub mod window;

pub use window::{ActionsToolbarEditorWindow, ActionsToolbarWindow, QuickTaskEditorWindow};
