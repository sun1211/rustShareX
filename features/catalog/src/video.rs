//! The video tools' adapters for a composition root that has none of its own (the command line, the catalog tests).
//!
//! Original: none. The four video-tool features (`video_tools`, `video_trimmer`, `video_player`, `gif_tools`) own the
//! converter, trimmer, thumbnailer and GIF trimmer jobs. A job handler only counts a request to open a window, so it
//! needs no adapter; the work behind the window does. A root without the real picture adapters (the desktop has
//! them) therefore gets FFmpeg over the platform and picture steps that answer "not available here", the way
//! [`sx_feature_capture::CaptureAdapters::headless`] does for the capture shell. That keeps the five jobs of plan gap
//! G4 handled in every composition, so `jobs.status` has nothing pending.

use crate::VideoAdapters;
use std::sync::Arc;
use sx_contracts::image::RgbaImage;
use sx_contracts::os::Os;
use sx_feature_recording::ffmpeg::locate::{FfmpegStatus, Locator};
use sx_feature_recording::ffmpeg::source::Arch;
use sx_feature_recording::ffmpeg::state::FfmpegDeps as RecordingFfmpeg;
use sx_feature_tools_video::handles::{FfmpegDeps, FfmpegLocator, GifRaster, RasterError};
use sx_feature_tools_video::video_tools::{SheetComposer, SheetRequest, VideoDeps};
use sx_platform::bundle::Platform;

/// Finds FFmpeg through the recording feature's locator (the app's copy, the PATH, the system folders).
pub struct RecordingLocator {
    /// The recording feature's locator.
    pub locator: Locator,
}

impl FfmpegLocator for RecordingLocator {
    fn ensure(&self) -> Option<String> {
        // Only a working program counts; a missing one leaves the offer to the recorder's downloader
        match self.locator.check(false, "") {
            FfmpegStatus::Ready { path, .. } => Some(path),
            FfmpegStatus::Missing | FfmpegStatus::Unusable { .. } => None,
        }
    }
}

/// The sentence a picture step answers where no picture adapter exists.
const NO_PICTURES: &str = "Pictures are not available in this composition.";

/// GIF steps of a composition without picture codecs: every one answers [`NO_PICTURES`].
struct NoRaster;

impl GifRaster for NoRaster {
    fn decode(&self, _gif: &[u8]) -> Result<Vec<RgbaImage>, RasterError> {
        Err(RasterError(NO_PICTURES.to_owned()))
    }

    fn encode(
        &self,
        _frames: &[RgbaImage],
        _delays_cs: &[u32],
        _looped: bool,
        _repeat: u32,
    ) -> Result<Vec<u8>, RasterError> {
        Err(RasterError(NO_PICTURES.to_owned()))
    }

    fn make(
        &self,
        _images: &[Vec<u8>],
        _delay_ms: u32,
        _looped: bool,
        _repeat: u32,
    ) -> Result<Vec<u8>, RasterError> {
        Err(RasterError(NO_PICTURES.to_owned()))
    }

    fn preview(&self, _images: &[Vec<u8>]) -> Result<Vec<Vec<u8>>, RasterError> {
        Err(RasterError(NO_PICTURES.to_owned()))
    }

    fn png(&self, _frame: &RgbaImage) -> Result<Vec<u8>, RasterError> {
        Err(RasterError(NO_PICTURES.to_owned()))
    }
}

/// The contact sheet of a composition without picture codecs.
struct NoSheet;

impl SheetComposer for NoSheet {
    fn compose(&self, _request: &SheetRequest) -> Result<Vec<u8>, String> {
        Err(NO_PICTURES.to_owned())
    }
}

impl VideoAdapters {
    /// Adapters over the platform's files and processes with FFmpeg found the way the recorder finds it; the picture
    /// steps (contact sheet, GIF codecs) answer "not available". A root with real picture adapters passes its own.
    pub fn headless(platform: &Platform, os: Os, arch: Arch, path_env: &str) -> Self {
        let recording = RecordingFfmpeg::new(platform, os, arch, path_env.to_owned());
        let ffmpeg: Arc<dyn FfmpegLocator> = Arc::new(RecordingLocator {
            locator: recording.locator(),
        });
        let fs = Arc::clone(&platform.fs);
        let process = Arc::clone(&platform.process);
        Self {
            tools: VideoDeps {
                fs: Arc::clone(&fs),
                process: Arc::clone(&process),
                ffmpeg: Arc::clone(&ffmpeg),
                composer: Arc::new(NoSheet),
                // A clock-derived fraction is random enough to pick frames
                random: Arc::new(|| {
                    f64::from(
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map_or(0, |d| d.subsec_nanos()),
                    ) / 1_000_000_000.0
                }),
                // No `%variables%` to resolve without the settings' folder rules
                expand: Arc::new(|folder| folder.to_owned()),
            },
            trimmer: FfmpegDeps {
                fs: Arc::clone(&fs),
                process,
                ffmpeg,
            },
            gif_fs: fs,
            gif_raster: Arc::new(NoRaster),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sx_kernel::testing::fake_platform;

    /// Covers: [FS-04-01] a root without picture adapters still gets a complete set; its picture steps refuse politely.
    #[test]
    fn headless_adapters_refuse_picture_work_with_a_sentence_and_never_panic() {
        let adapters = VideoAdapters::headless(&fake_platform(), Os::Macos, Arch::Arm64, "");
        // 1. Every GIF step answers the same sentence
        let raster = &adapters.gif_raster;
        let refused = [
            raster.decode(&[]).err(),
            raster.encode(&[], &[], false, 0).err(),
            raster.make(&[], 100, false, 0).err(),
            raster.preview(&[]).map(|_| ()).err(),
        ];
        // Each answer is the same refusal
        for error in refused {
            assert_eq!(error, Some(RasterError(NO_PICTURES.to_owned())));
        }
        // 2. The random source stays in [0, 1) as the frame picker needs
        let draw = (adapters.tools.random)();
        assert!((0.0..1.0).contains(&draw), "{draw}");
        // 3. Folders pass through unexpanded
        assert_eq!((adapters.tools.expand)("%y/shots"), "%y/shots");
    }
}
