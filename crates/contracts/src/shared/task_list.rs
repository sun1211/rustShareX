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
#[serde(rename_all = "camelCase")]
pub struct TaskRow {
    /// Task id.
    pub id: TaskId,
    /// Display name key or file name.
    pub name: String,
    /// Current phase.
    pub phase: TaskPhase,
    /// Progress 0..=100.
    pub percent: u8,
    /// `image`, `text` or `file` (what the thumbnail grid draws).
    #[serde(default)]
    pub data_type: String,
    /// The local file, when the task has one.
    #[serde(default)]
    pub file_path: Option<String>,
    /// The local thumbnail file.
    #[serde(default)]
    pub thumbnail_path: Option<String>,
    /// The result URL.
    #[serde(default)]
    pub url: Option<String>,
    /// The shortened URL.
    #[serde(default)]
    pub short_url: Option<String>,
    /// The thumbnail URL.
    #[serde(default)]
    pub thumbnail_url: Option<String>,
    /// The deletion URL.
    #[serde(default)]
    pub deletion_url: Option<String>,
    /// The status in words (the tile's tooltip).
    #[serde(default)]
    pub status_text: String,
    /// How many errors the result has.
    #[serde(default)]
    pub error_count: usize,
}

impl TaskRow {
    /// A row with only the fields every task has; the grid fields (file, URLs, status text) start empty.
    pub fn new(id: TaskId, name: impl Into<String>, phase: TaskPhase, percent: u8) -> Self {
        Self {
            id,
            name: name.into(),
            phase,
            percent,
            data_type: String::new(),
            file_path: None,
            thumbnail_path: None,
            url: None,
            short_url: None,
            thumbnail_url: None,
            deletion_url: None,
            status_text: String::new(),
            error_count: 0,
        }
    }
}

/// All tasks, newest last.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TaskList {
    /// Rows in creation order.
    pub rows: Vec<TaskRow>,
}
