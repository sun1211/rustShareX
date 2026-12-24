//! The Studio over the platform, with FFmpeg found the way the recorder finds it (X19, plan v8 K-08).

use std::sync::Arc;
use sx_contracts::os::Os;
use sx_feature_recording::ffmpeg::locate::FfmpegStatus;
use sx_feature_recording::ffmpeg::source::Arch;
use sx_feature_recording::ffmpeg::state::FfmpegDeps;
use sx_feature_studio::hub::StudioHub;
use sx_platform::bundle::Platform;

/// The name of a CPU in the table of the speech engine.
pub(crate) fn arch_name(arch: Arch) -> &'static str {
    // As Rust names them
    match arch {
        Arch::X64 => "x86_64",
        Arch::Arm64 => "aarch64",
        Arch::Ia32 => "x86",
    }
}

/// The hub of the Studio editor; the root that draws its window keeps a copy.
pub fn studio_hub(platform: &Platform, os: Os, arch: Arch, path_env: &str) -> Arc<StudioHub> {
    let locator = FfmpegDeps::new(platform, os, arch, path_env.to_owned()).locator();
    // Only an FFmpeg that runs counts
    let find = move |chosen: Option<&str>| match locator.check(chosen.is_some(), chosen.unwrap_or_default()) {
        FfmpegStatus::Ready { path, .. } => Some(path),
        FfmpegStatus::Missing | FfmpegStatus::Unusable { .. } => None,
    };
    let hub = StudioHub::new(
        Arc::clone(&platform.process),
        Arc::clone(&platform.fs),
        Arc::new(find),
    );
    hub.set_speaker(Arc::clone(&platform.sound));
    hub
}
