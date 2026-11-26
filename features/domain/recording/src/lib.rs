//! The `recording` feature. R8-01 adds FFmpeg management (`ffmpeg`); R8-02 adds media-device enumeration
//! (`devices`). The recorder, the GIF encoder and the recording window are later cards of phase R8.
//!
//! Original: `ShareX.ScreenCaptureLib` (`FFmpegOptions`, `FFmpegDownloader`, `FFmpegUpdateChecker`). Ported from:
//! `$TS packages/core/src/features/recording/` and `services/ffmpeg-service.ts`. No UI here.

pub mod devices;
pub mod ffmpeg;

use ffmpeg::source::Arch;
use ffmpeg::state::{FfmpegDeps, FfmpegEnv, FfmpegSettings, FfmpegState};
use std::sync::Arc;
use sx_contracts::os::Os;
use sx_kernel::{Feature, FeatureKind, InstallError, Installer};
use sx_platform::bundle::Platform;

/// The feature. Holds the platform pieces its jobs need (the kernel's job environment does not carry them yet).
pub struct Recording {
    deps: Arc<FfmpegDeps>,
}

impl Recording {
    /// Recording on this platform. `path_env` is the value of `PATH` (the platform traits have no environment
    /// access, so the composition root reads it).
    pub fn new(platform: &Platform, os: Os, arch: Arch, path_env: String) -> Self {
        Self {
            deps: Arc::new(FfmpegDeps::new(platform, os, arch, path_env)),
        }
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
        ffmpeg::commands::install_commands(ins)
    }
}
