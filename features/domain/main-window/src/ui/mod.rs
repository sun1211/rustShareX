//! The egui content of the main window (S-SHELL-01..03), behind the `ui` feature (plan R5-09, convention §8).
//!
//! Original: `MainWindow.axaml(.cs)`. Ported from: `$TS packages/ui-dom/src/main-window/*.tsx`. Order of the pieces:
//! `model` (what is read), `popup` and `state` (pure interaction rules), `events` (what the user asked for and the
//! commands it becomes), `render` (drawing, one `render_*` call per branch), `window` (the shell's window content).

pub mod events;
pub mod grid;
pub mod model;
pub mod pictures;
pub mod popup;
pub mod popups;
pub mod render;
pub mod state;
pub mod tools;
pub mod visible;
pub mod window;

pub use events::{Action, apply_actions, apply_actions_with, menu_intents, menu_intents_with};
pub use model::{MainData, TaskMenuNode, TaskView};
pub use pictures::Files;
pub use state::MainState;
pub use window::{HostParts, HotkeySource, MainWindow};
