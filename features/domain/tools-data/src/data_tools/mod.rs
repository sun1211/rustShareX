//! The QR, hash, metadata and indexer windows of the data tools (plan R9-04): shared window state, the host that joins
//! the services, and the kernel feature.

pub mod feature;
pub mod host;
pub mod hub;
pub mod real;
#[cfg(feature = "ui")]
pub mod ui;

pub use feature::DataToolsFeature;
pub use host::{DataTools, ToolsIo};
pub use hub::{DataToolsHub, Slot, Tool};
