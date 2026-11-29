//! The `capture` feature: every capture kind as a kernel command (flow 05, plan R5-10 / C-20).
//!
//! Original: `CaptureBase`, `CaptureFullscreen/Monitor/Window/Region/Last/Custom*` and the `HotkeyType` capture jobs.
//! Ported from: `$TS packages/core/src/services/capture-service.ts`. No UI here: the region overlay and the shell
//! windows arrive through [`CaptureAdapters`] (card R5-11 builds the overlay). A finished shot becomes an
//! `ImageCaptured` event, which the tasks feature turns into `tasks.start_image` (never lost, convention §11.4).

pub mod commands;
pub mod flow;
pub mod model;
pub mod overlay;
pub mod pixels;
pub mod ports;
pub mod settings;
pub mod state;
pub mod targets_cache;
#[cfg(feature = "ui")]
pub mod ui;
pub mod warmup;

pub use flow::CaptureFlow;
pub use model::{CaptureKind, CaptureOptions, CapturedShot, Metadata, Outcome};
pub use ports::{
    CaptureAdapters, CaptureShell, DesktopIcons, Message, RegionSelector, Restore, SelectMode, SelectRequest,
    Selection, Settle, WindowActivator,
};
pub use settings::CaptureSettings;
pub use state::{CaptureDeps, CaptureEnv, CaptureState};

use std::collections::HashMap;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};
use sx_contracts::contrib::job_handler::JobHandler;
use sx_contracts::jobs::JobKind;
use sx_kernel::{Feature, FeatureKind, InstallError, Installer};
use sx_platform::bundle::Platform;

/// The feature. Holds the capture flow its jobs run (the kernel's job environment does not carry the platform yet).
pub struct Capture {
    deps: Arc<CaptureDeps>,
}

impl Capture {
    /// Capture on the platform's capturer, windows, cursor and sound, with the shell pieces in `adapters`.
    pub fn new(platform: &Platform, adapters: CaptureAdapters) -> Self {
        Self::with_flow(CaptureFlow::new(platform, adapters))
    }

    /// Capture over an explicit flow (tests wrap the fakes to record calls).
    pub fn with_flow(flow: CaptureFlow) -> Self {
        Self {
            deps: Arc::new(CaptureDeps {
                flow,
                pending: Mutex::new(HashMap::new()),
                region_shots: Mutex::new(HashMap::new()),
                next_pending: AtomicU64::new(1),
            }),
        }
    }
}

impl Feature for Capture {
    fn id(&self) -> &'static str {
        "capture"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // The flow first: commands read it from this slice.
        ins.slice(false, CaptureEnv(Arc::clone(&self.deps)))?;
        ins.slice(true, CaptureState::default())?;
        commands::install(ins)?;
        // The capture jobs of the original `HotkeyType`, each running its kind with the request's settings.
        for (job, command) in [
            (JobKind::PrintScreen, "capture.fullscreen"),
            (JobKind::ActiveMonitor, "capture.active_monitor"),
            (JobKind::ActiveWindow, "capture.active_window"),
            (JobKind::CustomWindow, "capture.custom_window"),
            (JobKind::CustomRegion, "capture.custom_region"),
            (JobKind::RectangleRegion, "capture.region"),
            (JobKind::LastRegion, "capture.last_region"),
        ] {
            ins.job_handler(JobHandler { job, command })?;
        }
        Ok(())
    }
}
