//! The egui content of the editor window (S-ED-01), behind the `ui` feature (plan R6-01, convention §8).
//!
//! Original: `ImageEditorForm` canvas host. Ported from: `$TS packages/ui-dom/src/editor/{canvas,session}/*.tsx`.
//! Order of the pieces: `model` (what the screen shows), `events` (egui input to canvas events), `render` (drawing, one
//! `render_*` call per branch), `window` (the shell's window content and the texture upload).

pub mod background;
pub mod background_render;
pub mod bars;
pub mod bars_render;
pub mod events;
mod inline_text;
pub mod model;
pub mod panels;
pub mod panels_render;
mod probe;
pub mod render;
mod shortcuts;
pub mod start;
pub mod start_render;
pub mod window;
pub mod window_host;

pub use model::{EditorView, MenuRow};
pub use render::{Action, Draw, Frame, show_editor};
pub use window::EditorWindow;
