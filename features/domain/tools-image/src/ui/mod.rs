//! The egui windows of the image tools (plan R9-02, R9-05), behind the `ui` feature (convention §8). Order of the
//! pieces per window: `*_model` (what the screen shows and does), `*_render` (drawing, one `render_*` call per
//! branch), `window` (the shell's window contents); `widgets` holds the shared drawing helpers.

pub mod analyze_model;
pub mod analyze_render;
pub mod options_model;
pub mod options_render;
pub mod remover_model;
pub mod remover_render;
pub mod tool_model;
pub mod tool_render;
pub mod widgets;
pub mod window;

pub use window::{AnalyzeOptionsWindow, AnalyzeWindow, RemoverWindow, ToolWindow, run_tool_frame};
