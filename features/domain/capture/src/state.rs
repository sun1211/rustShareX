//! Slices of the capture feature. Nothing here holds picture data or user content; `state.inspect` shows all of it
//! except the private handles.

use crate::flow::CaptureFlow;
use crate::model::Outcome;
use serde::{Serialize, Serializer};
use std::collections::HashMap;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};

/// The services a capture job needs. Jobs do not receive the platform bundle, so the feature keeps the flow and the
/// finished outcomes that wait for their completion command.
pub struct CaptureDeps {
    /// The capture flow (platform pieces and shell adapters).
    pub flow: CaptureFlow,
    /// Outcomes of finished jobs, taken by `capture.done` (pixels cannot travel in command params).
    pub pending: Mutex<HashMap<u64, Outcome>>,
    /// Pixels of finished region picks, taken by `capture.region_shot_done`.
    pub region_shots: Mutex<
        HashMap<
            u64,
            (
                sx_contracts::image::RgbaImage,
                sx_geometry::Rect<sx_geometry::Physical>,
            ),
        >,
    >,
    /// Source of the keys of `pending`.
    pub next_pending: AtomicU64,
}

/// Holds [`CaptureDeps`] in a slice so a command can reach them (`Command::run` has no `self`). Never written.
#[derive(Clone)]
pub struct CaptureEnv(pub Arc<CaptureDeps>);

impl Serialize for CaptureEnv {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // There is nothing worth showing about the handles.
        serializer.serialize_unit()
    }
}

/// What the captures are doing and did last.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureState {
    /// Captures started and not yet finished.
    pub in_flight: u32,
    /// Captures that became an image task.
    pub captured: u64,
    /// Captures that ended with nothing (cancel, window not found).
    pub empty: u64,
    /// Captures that failed.
    pub failed: u64,
    /// Name of the kind of the last capture that became a task.
    pub last_kind: Option<String>,
    /// Translation key of why the last capture failed; cleared by the next success.
    pub last_error: Option<String>,
    /// A region was captured before, so `LastRegion` can repeat it.
    pub has_last_region: bool,
    /// The task id given to the last shot.
    pub last_task: Option<u64>,
    /// The next task id this feature will give (always above every id in the task list).
    pub next_task: u64,
    /// The adjusted after-capture mask of the last shot (the task pipeline reads the global settings today).
    pub last_after_capture: u32,
    /// False when the last shot was already annotated in the overlay.
    pub last_allow_annotation: bool,
}
