//! The `recording` feature. R8-01 adds FFmpeg management (`ffmpeg`); R8-02 adds media-device enumeration
//! (`devices`). The recorder, the GIF encoder and the recording window are later cards of phase R8.
//!
//! Original: `ShareX.ScreenCaptureLib` (`FFmpegOptions`, `FFmpegDownloader`, `FFmpegUpdateChecker`). Ported from:
//! `$TS packages/core/src/features/recording/` and `services/ffmpeg-service.ts`. No UI here.

pub mod commands;
pub mod devices;
pub mod ffmpeg;
pub mod hub;
pub mod recorder;
mod screen_feed;
pub mod settings;
pub mod studio;
pub mod telemetry;
#[cfg(feature = "ui")]
pub mod ui;

/// The English strings of the recording windows (Fluent).
pub const RECORDING_EN: &str = include_str!("../i18n/en.ftl");

use commands::{HeadlessHost, RecordingDeps, RecordingEnv, RecordingState};
use ffmpeg::source::Arch;
use ffmpeg::state::{FfmpegDeps, FfmpegEnv, FfmpegSettings, FfmpegState};
use recorder::RecorderHost;
use std::sync::Arc;
use studio::StudioServices;
use sx_contracts::contrib::job_handler::JobHandler;
use sx_contracts::jobs::JobKind;
use sx_contracts::os::Os;
use sx_kernel::{Feature, FeatureKind, InstallError, Installer};
use sx_platform::bundle::Platform;

/// The feature. Holds the platform pieces its jobs need (the kernel's job environment does not carry them yet).
pub struct Recording {
    deps: Arc<FfmpegDeps>,
    recording: Arc<RecordingDeps>,
}

impl Recording {
    /// Recording on this platform. `path_env` is the value of `PATH` (the platform traits have no environment
    /// access, so the composition root reads it).
    pub fn new(platform: &Platform, os: Os, arch: Arch, path_env: String) -> Self {
        Self::with_host(platform, os, arch, path_env, Arc::new(HeadlessHost))
    }

    /// Recording whose region pick, confirmations and file hand-over come from the app's `host` (the recorder UI).
    pub fn with_host(
        platform: &Platform,
        os: Os,
        arch: Arch,
        path_env: String,
        host: Arc<dyn RecorderHost>,
    ) -> Self {
        let deps = Arc::new(FfmpegDeps::new(platform, os, arch, path_env));
        let services = StudioServices::new(platform);
        let recording = Arc::new(RecordingDeps::new(Arc::clone(&deps), host).with_studio(services));
        Self { deps, recording }
    }

    /// Lists devices from `source` instead of asking FFmpeg (a test, a host with a native listing).
    #[must_use]
    pub fn with_listing_source(self, source: Arc<dyn devices::DeviceListingSource>) -> Self {
        self.recording.set_listing_source(source);
        self
    }

    /// The recorder, for the UI that shows its state and sends it the bar's buttons.
    pub fn recorder(&self) -> Arc<recorder::Recorder> {
        Arc::clone(&self.recording.recorder)
    }
}

impl Feature for Recording {
    fn id(&self) -> &'static str {
        "recording"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // The platform pieces first: commands read them from this slice
        ins.slice(false, FfmpegEnv(Arc::clone(&self.deps)))?;
        // The options this feature owns until the settings feature exists
        ins.slice(false, FfmpegSettings::default())?;
        // The state windows and the control channel read
        ins.slice(true, FfmpegState::default())?;
        ffmpeg::commands::install_commands(ins)?;
        // The recording runs: the recorder's handles, the state of the last run, then the commands
        ins.slice(false, RecordingEnv(Arc::clone(&self.recording)))?;
        ins.slice(true, RecordingState::default())?;
        commands::install(ins)?;
        // The recording jobs of the original `HotkeyType`, each running its command with the request's settings
        for (job, command) in [
            (JobKind::ScreenRecorder, "recording.screen"),
            (
                JobKind::ScreenRecorderActiveWindow,
                "recording.screen_active_window",
            ),
            (
                JobKind::ScreenRecorderCustomRegion,
                "recording.screen_custom_region",
            ),
            (JobKind::StartScreenRecorder, "recording.screen_start"),
            (JobKind::ScreenRecorderGIF, "recording.gif"),
            (
                JobKind::ScreenRecorderGIFActiveWindow,
                "recording.gif_active_window",
            ),
            (
                JobKind::ScreenRecorderGIFCustomRegion,
                "recording.gif_custom_region",
            ),
            (JobKind::StartScreenRecorderGIF, "recording.gif_start"),
            // Not in the original (X19): records raw tracks and opens the Studio editor
            (JobKind::StudioRecording, "recording.studio"),
            (JobKind::StopScreenRecording, "recording.stop"),
            (JobKind::PauseScreenRecording, "recording.pause"),
            (JobKind::AbortScreenRecording, "recording.abort"),
        ] {
            ins.job_handler(JobHandler { job, command })?;
        }
        Ok(())
    }
}
