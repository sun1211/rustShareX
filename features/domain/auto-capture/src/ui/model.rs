//! What the auto capture window shows, computed from the feature's slices.
//!
//! Original: `AutoCaptureForm`. Ported from: `$TS packages/ui-dom/src/tools/auto-capture/auto-capture-window.tsx`.

use crate::model::{AutoCaptureOptions, Region};
use crate::state::AutoCaptureState;

/// The two ways to choose what is captured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// The whole virtual screen.
    Fullscreen,
    /// The stored region.
    Region,
}

/// The status line.
#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    /// Nothing runs.
    Ready,
    /// Waiting for the next shot.
    Running {
        /// Seconds until the next shot.
        seconds: u64,
        /// Percent of the wait that has passed, rounded.
        percent: u64,
        /// Pictures taken so far.
        count: u64,
    },
    /// A shot is being taken.
    Capturing {
        /// Pictures taken so far.
        count: u64,
    },
}

/// Everything the window draws.
#[derive(Clone, Debug, PartialEq)]
pub struct AutoView {
    /// The chosen mode.
    pub mode: Mode,
    /// The stored region, when there is one.
    pub region: Option<Region>,
    /// The status line.
    pub status: Status,
    /// A run is under way (options are locked).
    pub running: bool,
    /// Seconds between shots.
    pub repeat: f64,
    /// Hide the main window while running.
    pub minimize: bool,
    /// Postpone shots while tasks are busy.
    pub wait: bool,
}

impl AutoView {
    /// The region button works in region mode while nothing runs.
    pub fn can_select(&self) -> bool {
        self.mode == Mode::Region && !self.running
    }

    /// The action of the Start/Stop button.
    pub fn start_stop_action(&self) -> super::render::AutoAction {
        // Running stops, otherwise it starts
        if self.running {
            super::render::AutoAction::Stop
        } else {
            super::render::AutoAction::Start
        }
    }

    /// Start needs the full screen or a stored region.
    pub fn can_start(&self) -> bool {
        self.mode == Mode::Fullscreen || self.region.is_some()
    }
}

/// The view from the slices and the mode the user picked (`None` follows the stored region).
pub fn build_view(options: &AutoCaptureOptions, state: &AutoCaptureState, picked: Option<Mode>) -> AutoView {
    // Without a choice the mode follows whether a region is stored
    let mode = picked.unwrap_or(if options.region.is_some() {
        Mode::Region
    } else {
        Mode::Fullscreen
    });
    // A shot in flight, a countdown, or nothing
    let status = if state.capturing {
        Status::Capturing { count: state.count }
    } else if state.running {
        Status::Running {
            seconds: state.seconds_left,
            percent: state.percent.round() as u64,
            count: state.count,
        }
    } else {
        Status::Ready
    };
    AutoView {
        mode,
        region: options.region,
        status,
        running: state.running,
        repeat: options.repeat_time,
        minimize: options.minimize_to_tray,
        wait: options.wait_upload,
    }
}
