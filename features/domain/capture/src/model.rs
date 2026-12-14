//! Value types of the capture feature: the kinds, the per-call options and the finished shot.
//!
//! Original: `CaptureHelpers` kinds and `TaskMetadata`. Ported from: `$TS packages/core/src/services/capture-service.ts`
//! (`CaptureKind`, `CaptureOptions`, `CaptureMetadata`, `CaptureImageRequest`).

use serde::{Deserialize, Serialize};
use sx_contracts::flags::AfterCaptureTasks;
use sx_contracts::image::RgbaImage;
use sx_geometry::{Physical, Rect};

/// What to capture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CaptureKind {
    /// Every display joined (`PrintScreen`).
    Fullscreen,
    /// One display by index (the monitor menu).
    Monitor,
    /// The display under the cursor (`ActiveMonitor`).
    ActiveMonitor,
    /// A window picked from the window menu.
    Window,
    /// The foreground window (`ActiveWindow`).
    ActiveWindow,
    /// The window whose title the settings name (`CustomWindow`).
    CustomWindow,
    /// The rectangle the settings name (`CustomRegion`).
    CustomRegion,
    /// A rectangle the user draws (`RectangleRegion`).
    Region,
    /// The rectangle of the last region capture (`LastRegion`).
    LastRegion,
}

impl CaptureKind {
    /// Every kind, in the order of the original menu.
    pub const ALL: [CaptureKind; 9] = [
        Self::Fullscreen,
        Self::Monitor,
        Self::ActiveMonitor,
        Self::Window,
        Self::ActiveWindow,
        Self::CustomWindow,
        Self::CustomRegion,
        Self::Region,
        Self::LastRegion,
    ];

    /// The kinds `ImageEffectOnlyRegionCapture` keeps the effects for.
    pub fn is_region(self) -> bool {
        matches!(self, Self::Region | Self::LastRegion)
    }

    /// Stable name for logs and `state.inspect` (the serde name).
    pub fn name(self) -> &'static str {
        match self {
            Self::Fullscreen => "fullscreen",
            Self::Monitor => "monitor",
            Self::ActiveMonitor => "active-monitor",
            Self::Window => "window",
            Self::ActiveWindow => "active-window",
            Self::CustomWindow => "custom-window",
            Self::CustomRegion => "custom-region",
            Self::Region => "region",
            Self::LastRegion => "last-region",
        }
    }
}

/// Per-call options of a capture.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CaptureOptions {
    /// Hide the main window during the capture (menu items pass true, the tray false).
    pub auto_hide_form: bool,
    /// `Monitor`: zero-based display index.
    pub monitor_index: Option<usize>,
    /// `Window`: the window picked from the menu.
    pub window: Option<sx_platform::windows::WindowInfo>,
}

/// The window a shot shows (`%t`, `%pn`); empty when it is unknown. Memory only: never logged or in state.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Metadata {
    /// Window title.
    pub window_title: Option<String>,
    /// Owning process name.
    pub process_name: Option<String>,
}

/// A finished capture, ready for the image task.
#[derive(Clone, Debug, PartialEq)]
pub struct CapturedShot {
    /// What was captured.
    pub kind: CaptureKind,
    /// The pixels.
    pub image: RgbaImage,
    /// Where the picture sits in the virtual screen (physical pixels).
    pub bounds: Rect<Physical>,
    /// The window it shows.
    pub metadata: Metadata,
    /// After-capture tasks of this run, already adjusted (flow 05 §1.5).
    pub after_capture: AfterCaptureTasks,
    /// False when the user already annotated in the region overlay.
    pub allow_annotation: bool,
}

/// What a capture call produced.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    /// The shot; `None` for a cancel, a missing window or a failure.
    pub shot: Option<CapturedShot>,
    /// Translation key of why nothing was captured, when it was a failure rather than a cancel.
    pub error: Option<&'static str>,
    /// The effective task settings of the run, when it brought some; they travel with the picture to its task.
    pub task_settings: Option<serde_json::Value>,
}
