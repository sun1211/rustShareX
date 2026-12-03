//! The history windows (S-HIST-01, S-HIST-02): the list with search and filters, the image grid, the item menu and the
//! prompts. `logic` holds the decisions, `render` draws, `window` connects them to the shell.

pub mod logic;
pub mod overlays;
pub mod render;
pub mod window;

pub use window::{HistoryWindow, ImageHistoryWindow};
