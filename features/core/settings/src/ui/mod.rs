//! The application settings window (S-SET-01): the page model, the pages and the drawing.
//!
//! Original: `ApplicationSettingsWindow`. Ported from: `$TS packages/ui-dom/src/settings/` and
//! `packages/core/src/features/settings-ui/`. The decisions are in `model`, the data in `pages`, the drawing in
//! `render`, the commands in `events`; `window` connects them to the shell.

pub mod backup;
pub mod editors;
pub mod events;
pub mod page_icons;
pub mod pages;
pub mod render;
pub mod render_editors;
pub mod report;
pub mod window;
pub mod windows;
pub mod wizard;

pub use crate::SETTINGS_EN;
pub use events::Action;
pub use pages::{application_pages, settings_pages};
/// The page model lives in `sx-settings-model` so the workflows feature can reuse it.
pub use sx_settings_model as model;
pub use window::SettingsWindow;
