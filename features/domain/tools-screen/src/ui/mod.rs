//! The egui windows of the screen tools (plan R9-03, R9-06), behind the `ui` feature (convention §8). Order of the
//! pieces per window: `*_model` (what the screen shows and does), `*_render` (drawing, one `render_*` call per
//! branch), `window` (the shell's window contents); `widgets` holds the shared drawing helpers.

pub mod color_model;
pub mod color_render;
pub mod highlighter_model;
pub mod highlighter_render;
pub mod ruler_model;
pub mod ruler_render;
pub mod screen_model;
pub mod screen_render;
pub mod widgets;
pub mod window;

pub use window::{ColorWindow, MouseHighlighterWindow, MouseOverlayWindow, RulerWindow, ScreenPickerWindow};
