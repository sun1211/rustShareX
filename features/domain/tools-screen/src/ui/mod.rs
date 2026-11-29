//! The egui windows of the screen tools (plan R9-03, R9-06), behind the `ui` feature (convention §8). Order of the
//! pieces per window: `*_model` (what the screen shows and does), `*_render` (drawing, one `render_*` call per
//! branch), `window` (the shell's window contents); `widgets` holds the shared drawing helpers.

pub mod borderless_model;
pub mod borderless_render;
pub mod clipboard_model;
pub mod clipboard_render;
pub mod color_model;
pub mod color_render;
pub mod highlighter_model;
pub mod highlighter_render;
pub mod inspect_model;
pub mod inspect_render;
pub mod monitor_test_model;
pub mod monitor_test_render;
pub mod network_model;
pub mod network_render;
pub mod ruler_model;
pub mod ruler_render;
pub mod screen_model;
pub mod screen_render;
pub mod system_window;
pub mod widgets;
pub mod window;

pub use system_window::{
    BorderlessWindow, ClipboardViewerWindow, InspectWindow, MonitorTestWindow, NetworkMonitorWindow,
};
pub use window::{ColorWindow, MouseHighlighterWindow, MouseOverlayWindow, RulerWindow, ScreenPickerWindow};
