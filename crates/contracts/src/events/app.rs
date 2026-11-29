//! App lifecycle events.

use super::Event;

/// Startup finished and the main window may show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppReady;

/// The app is about to exit (after the shutdown sequence began).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppExiting;

impl Event for AppReady {}
impl Event for AppExiting {}

/// An app-shell job ran: the host (tray, windows, exit) or the feature that owns the window acts on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShellJob {
    /// The job.
    pub job: crate::jobs::JobKind,
}

impl Event for ShellJob {}
