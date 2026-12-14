//! The toast window (S-SHELL-08, alias S-COM-10): what it shows, how its timer runs and what a click becomes.
//!
//! Original: `NotificationWindow`. Ported from: `$TS packages/ui-dom/src/toast/toast.tsx` and
//! `apps/desktop/src/main/adapters/{toast-notifier,sound-player}.ts`. The decisions are in `logic`, the drawing in
//! `render`, the commands in `events`; `window` connects them to the shell.

pub mod events;
pub mod logic;
pub mod render;
pub mod window;

pub use crate::NOTIFICATIONS_EN;
pub use events::Action;
pub use logic::WorkArea;
pub use window::ToastWindow;
