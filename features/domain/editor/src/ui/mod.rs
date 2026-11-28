//! The egui content of the editor window (S-ED-01), behind the `ui` feature (plan R6-01, convention §8).
//!
//! Original: `ImageEditorForm` canvas host. Ported from: `$TS packages/ui-dom/src/editor/{canvas,session}/*.tsx`.
//! Order of the pieces: `model` (what the screen shows), `events` (egui input to canvas events), `render` (drawing, one
//! `render_*` call per branch), `window` (the shell's window content and the texture upload).

pub mod events;
pub mod model;
pub mod render;
pub mod window;

pub use model::{EditorView, MenuRow};
pub use render::{Action, Draw, Frame, show_editor};
pub use window::EditorWindow;
