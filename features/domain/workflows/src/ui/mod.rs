//! The hotkey settings window (S-SET-03) and the task settings window (S-SET-02) of the workflows.
//!
//! Original: `HotkeySettingsControl`, `TaskSettingsForm`. Ported from: `$TS packages/ui-dom/src/settings/hotkeys/` and
//! `packages/ui-dom/src/settings/task/`. The decisions are in `hotkey_state` and `hotkey_rows`, the drawing in
//! `hotkey_render`; `hotkey_window` connects them to the shell.

pub mod hotkey_render;
pub mod hotkey_rows;
pub mod hotkey_state;
pub mod hotkey_window;
pub mod job_picker;
pub mod keys;
pub mod page_icons;
pub mod task_editors;
pub mod task_render;
pub mod task_state;
pub mod task_toolbar;
pub mod task_window;

pub use crate::WORKFLOWS_EN;
pub use hotkey_window::HotkeySettingsWindow;
pub use task_window::{ListSource, TaskSettingsWindow};
