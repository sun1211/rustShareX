//! Image viewer (B-27 / R6-06): the rules, the sessions, the kernel job handler and the optional `ui` window (S-VIEW-01).

pub mod feature;
pub mod rules;
pub mod session;
#[cfg(feature = "ui")]
pub mod ui;

pub use feature::{Viewer, ViewerDeps, ViewerEnv, ViewerState};
pub use session::{ViewerHub, ViewerProbe, ViewerRequest, ViewerSession};

/// The English strings of the viewer window (Fluent).
pub const VIEWER_EN: &str = include_str!("../i18n/en.ftl");
