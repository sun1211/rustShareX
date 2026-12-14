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
    /// The after-capture flags of this run (bit mask), when the capturer decided them; `None` uses the global ones.
    pub after_capture: Option<u32>,
    /// Title of the captured window, when a window was captured (`%t` of the file name).
    pub window_title: Option<String>,
    /// Process of the captured window (`%pn` of the file name).
    pub process_name: Option<String>,
    /// The effective task settings of this run (a workflow's own sections, the defaults for the rest), when the run brought
    /// some; `None` follows the settings document.
    pub task_settings: Option<serde_json::Value>,
}

/// A region was picked in the overlay as pixels, without an image task (pin to screen, ruler).
#[derive(Clone, Debug, PartialEq)]
pub struct RegionPicked {
    /// Blob holding the pixels of the region.
    pub blob: BlobId,
    /// Left edge of the region, physical virtual-screen pixels.
    pub x: f64,
    /// Top edge of the region.
    pub y: f64,
    /// Width of the region.
    pub width: f64,
    /// Height of the region.
    pub height: f64,
}

/// A region pick ended without a picture (cancelled or failed), so a feature that waited for one can stop waiting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegionPickCancelled;

/// A file entered the app (file capture, drop, watch folder).
#[derive(Clone, Debug, PartialEq)]
pub struct FileCaptured {
    /// The task that owns the file.
    pub task: TaskId,
    /// Absolute path.
    pub path: String,
    /// The effective task settings of the run that made the file (a recording's workflow), when it brought some; `None`
    /// follows the settings document.
    pub task_settings: Option<serde_json::Value>,
}

impl Event for ImageCaptured {}
impl Event for FileCaptured {}
impl Event for RegionPicked {}
impl Event for RegionPickCancelled {}
