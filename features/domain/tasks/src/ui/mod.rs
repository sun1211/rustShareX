//! The pipeline dialogs (S-SHELL-12 quick task menu, S-PIPE-01 after capture, S-PIPE-02 before upload, S-PIPE-04 file
//! exists, S-PIPE-05/06 upload confirmations, the image effects choice): what they show, what they answer.
//!
//! Original: the `TaskSettingsForm`-family dialogs. Ported from: `$TS packages/ui-dom/src/pipeline/*.tsx`. Decisions
//! are in `logic`, the data in `model`, the drawing in `render`, the commands in `events`; `window` connects them to
//! the shell (answers go through `tasks.answer`).

pub mod after_upload;
mod chrome;
pub mod events;
pub mod logic;
pub mod model;
pub mod render;
pub mod state;
pub mod upload_shell;
pub mod upload_windows;
pub mod window;

pub use crate::TASKS_EN;
pub use events::Answer;
pub use window::PipelineWindow;
