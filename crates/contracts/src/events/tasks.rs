//! Task events.

use super::Event;
use crate::ids::TaskId;

/// A task finished (success or failure).
#[derive(Clone, Debug, PartialEq)]
pub struct TaskCompleted {
    /// The task.
    pub task: TaskId,
    /// True when it ended without error.
    pub ok: bool,
}

impl Event for TaskCompleted {}
