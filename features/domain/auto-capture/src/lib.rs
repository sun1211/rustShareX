//! The `auto_capture` feature: a screenshot every N seconds of a region or the whole screen (flow 12 §2, plan R8-06).
//!
//! Original: `AutoCaptureWindow`. Ported from: `$TS packages/core/src/services/auto-capture-service.ts`. No UI here;
//! the window (S-CAP-05) is a later card. Captures use the platform's `ScreenCapturer`; the finished pictures go to a
//! [`ShotSink`], which the tasks feature (R5-10) implements.

pub mod commands;
pub mod model;
pub mod rules;
pub mod shot;
pub mod state;
#[cfg(feature = "ui")]
pub mod ui;

/// The English strings of the auto capture window (Fluent).
pub const AUTO_CAPTURE_EN: &str = include_str!("../i18n/en.ftl");

pub use model::{AutoCaptureOptions, Region, ShotKind};
pub use shot::{Shot, ShotError, ShotSink};
pub use state::{AutoCaptureDeps, AutoCaptureEnv, AutoCaptureState, OptionsSlice};

use std::sync::Arc;
use sx_contracts::contrib::job_handler::JobHandler;
use sx_contracts::jobs::JobKind;
use sx_kernel::{Feature, FeatureKind, InstallError, Installer};
use sx_platform::bundle::Platform;

/// The feature. Holds the platform pieces its jobs need (the kernel's job environment does not carry them yet).
pub struct AutoCapture {
    deps: Arc<AutoCaptureDeps>,
}

impl AutoCapture {
    /// Auto capture on the platform's screen capturer, handing shots to `sink`.
    pub fn new(platform: &Platform, sink: Arc<dyn ShotSink>) -> Self {
        Self {
            deps: Arc::new(AutoCaptureDeps {
                capturer: Arc::clone(&platform.capturer),
                sink,
            }),
        }
    }
}

impl Feature for AutoCapture {
    fn id(&self) -> &'static str {
        "auto_capture"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // The platform pieces first: commands read them from this slice.
        ins.slice(false, AutoCaptureEnv(Arc::clone(&self.deps)))?;
        // The options and the run state, which the window reads.
        ins.slice(true, OptionsSlice::default())?;
        ins.slice(true, AutoCaptureState::default())?;
        commands::install(ins)?;
        // The three jobs of the original `HotkeyType`: open the window, start and stop without it.
        for (job, command) in [
            (JobKind::AutoCapture, "auto_capture.open_window"),
            (JobKind::StartAutoCapture, "auto_capture.start"),
            (JobKind::StopAutoCapture, "auto_capture.stop"),
        ] {
            ins.job_handler(JobHandler { job, command })?;
        }
        Ok(())
    }
}
