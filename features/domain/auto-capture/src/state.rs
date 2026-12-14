//! Slices of the auto capture feature. Nothing here holds picture data or user content; `state.inspect` shows all
//! of it except the private run settings.

use crate::model::{AutoCaptureOptions, Region};
use crate::shot::ShotSink;
use serde::{Serialize, Serializer};
use std::sync::Arc;
use sx_platform::capture::ScreenCapturer;

/// The services a shot needs. Jobs do not receive the platform bundle yet, so the composition root hands the pieces
/// over when it builds the feature.
pub struct AutoCaptureDeps {
    /// Takes the screenshots (the fake display layout in tests).
    pub capturer: Arc<dyn ScreenCapturer>,
    /// Receives the finished shots (the tasks feature, R5-10).
    pub sink: Arc<dyn ShotSink>,
}

/// Holds [`AutoCaptureDeps`] in a slice so a command can reach them (`Command::run` has no `self`). Never written.
#[derive(Clone)]
pub struct AutoCaptureEnv(pub Arc<AutoCaptureDeps>);

impl Serialize for AutoCaptureEnv {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // There is nothing worth showing about the handles.
        serializer.serialize_unit()
    }
}

/// The options the window edits (slice of the `auto_capture` feature; the settings feature persists them later).
#[derive(Clone, Debug, Default, Serialize)]
pub struct OptionsSlice(pub AutoCaptureOptions);

/// What the window shows and what the run is doing.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoCaptureState {
    /// A run is under way.
    pub running: bool,
    /// Pictures taken since the start.
    pub count: u64,
    /// Counts every start and stop; an older timer or shot answer is ignored.
    pub generation: u64,
    /// Length of the current wait in milliseconds.
    pub interval_ms: u64,
    /// How much of the wait has passed, in milliseconds.
    pub elapsed_ms: u64,
    /// Seconds until the next shot, rounded up.
    pub seconds_left: u64,
    /// The part of the wait that has passed, 0..=100.
    pub percent: f64,
    /// A shot is being taken right now.
    pub capturing: bool,
    /// The main window should be hidden (`AutoCaptureMinimizeToTray` while running).
    pub minimized: bool,
    /// How many times the window was asked to open (`AutoCapture` job).
    pub window_opens: u64,
    /// Translation key of why the last run ended by itself.
    pub last_error: Option<String>,
    /// The region fixed at the start of the run (the options may change meanwhile).
    #[serde(skip)]
    pub run_region: Option<Region>,
    /// The after-capture tasks fixed at the start of the run; `None` leaves them to the default task settings.
    #[serde(skip)]
    pub run_flags: Option<u32>,
}
