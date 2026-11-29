//! Scrolling capture (B-37 / R8-05): the hub the capture loop and the window share, and the optional `ui` window
//! (S-CAP-03). The loop itself is `sx_stitching::service`.

pub mod feature;
pub mod hub;
#[cfg(feature = "ui")]
pub mod ui;

pub use hub::{ScrollSnapshot, ScrollingBackend, ScrollingHub};

/// The English strings of the scrolling capture window (Fluent).
pub use feature::{Scrolling, ScrollingSignal};

/// The English strings of the scrolling window (Fluent).
pub const SCROLLING_EN: &str = include_str!("../i18n/en.ftl");

/// The documentation page the help button opens.
pub const HELP_URL: &str = "https://getsharex.com/docs/scrolling-screenshot";
