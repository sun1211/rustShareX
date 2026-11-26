//! Recording events.

use super::Event;
use crate::ids::TaskId;

/// A recording started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordingStarted {
    /// The recording's task.
    pub task: TaskId,
}

/// A recording stopped (finished, aborted or failed).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordingStopped {
    /// The recording's task.
    pub task: TaskId,
    /// True when it was aborted and the file discarded.
    pub aborted: bool,
}

impl Event for RecordingStarted {}
impl Event for RecordingStopped {}
