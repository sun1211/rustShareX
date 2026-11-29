//! The browser window (S-DEST-07). `logic` holds the decisions, `render` draws, `window` connects them to the shell.

pub mod logic;
pub mod render;
pub mod window;

pub use window::RemoteStorageWindow;
