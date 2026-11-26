//! Capture events.

use super::Event;
use crate::ids::{BlobId, TaskId};

/// A screenshot finished and its pixels are in a blob.
#[derive(Clone, Debug, PartialEq)]
pub struct ImageCaptured {
    /// The task that owns the capture.
    pub task: TaskId,
    /// Blob holding the pixels.
    pub blob: BlobId,
}

/// A file entered the app (file capture, drop, watch folder).
#[derive(Clone, Debug, PartialEq)]
pub struct FileCaptured {
    /// The task that owns the file.
    pub task: TaskId,
    /// Absolute path.
    pub path: String,
}

impl Event for ImageCaptured {}
impl Event for FileCaptured {}
