//! Plain data of auto capture: the region and the options the window edits.

use serde::{Deserialize, Serialize};
use sx_contracts::flags::AfterCaptureTasks;

/// A rectangle of the virtual screen in physical pixels (`Rect` of the `$TS` capture service).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Region {
    /// Left edge.
    pub x: i32,
    /// Top edge.
    pub y: i32,
    /// Width; a usable region has at least 1.
    pub width: i32,
    /// Height; a usable region has at least 1.
    pub height: i32,
}

impl Region {
    /// A region the capture can crop: both sides at least one pixel.
    pub fn is_usable(&self) -> bool {
        self.width >= 1 && self.height >= 1
    }
}

/// What a shot captures (`CaptureKind` of the `$TS` capture service).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShotKind {
    /// The whole virtual screen (no stored region).
    Fullscreen,
    /// The stored region.
    CustomRegion,
}

/// The auto capture options (`AutoCapture*` application settings, same defaults as the original).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoCaptureOptions {
    /// Seconds between shots (`AutoCaptureRepeatTime`, default 60).
    pub repeat_time: f64,
    /// Hide the main window while running (`AutoCaptureMinimizeToTray`, default on).
    pub minimize_to_tray: bool,
    /// Postpone a shot while tasks are busy (`AutoCaptureWaitUpload`, default on).
    pub wait_upload: bool,
    /// The stored region; `None` captures the full screen (`AutoCaptureRegion`).
    pub region: Option<Region>,
    /// After-capture tasks of the default task settings, as `AfterCaptureTasks` bits.
    pub after_capture: u32,
}

impl Default for AutoCaptureOptions {
    fn default() -> Self {
        Self {
            repeat_time: 60.0,
            minimize_to_tray: true,
            wait_upload: true,
            region: None,
            // The original's default `AfterCaptureJob`: CopyImageToClipboard, SaveImageToFile.
            after_capture: (AfterCaptureTasks::COPY_IMAGE_TO_CLIPBOARD
                | AfterCaptureTasks::SAVE_IMAGE_TO_FILE)
                .bits(),
        }
    }
}
