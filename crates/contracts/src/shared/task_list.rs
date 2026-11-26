//! The task list rows other features read.

use crate::ids::TaskId;
use serde::{Deserialize, Serialize};

/// Where a task is in its life.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TaskPhase {
    /// Waiting for a worker.
    #[default]
    Queued,
    /// Running.
    Running,
    /// Finished without error.
    Completed,
    /// Finished with an error.
    Failed,
    /// Stopped by the user.
    Cancelled,
}

/// One task row.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TaskRow {
    /// Task id.
    pub id: TaskId,
    /// Display name key or file name.
    pub name: String,
    /// Current phase.
    pub phase: TaskPhase,
    /// Progress 0..=100.
    pub percent: u8,
}

/// All tasks, newest last.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TaskList {
    /// Rows in creation order.
    pub rows: Vec<TaskRow>,
}
