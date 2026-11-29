//! The `video_tools` feature (R8-07): the video converter and the video thumbnailer, headless.
//!
//! Original: `VideoConverterForm`, `VideoThumbnailer`. Ported from: `$TS packages/core/src/services/
//! video-tools-service.ts` and `video-thumbnailer-service.ts`. The trimmer is R8-08. FFmpeg is found through the
//! [`FfmpegLocator`] handle the composition root supplies (the recording feature owns FFmpeg management and a feature
//! cannot use another feature); the sheet drawing is a [`SheetComposer`] (the raster lib is not built yet).

pub mod commands;
pub mod state;

use crate::handles::FfmpegLocator;
use state::{VideoEnv, VideoState};
use std::sync::Arc;
use sx_contracts::contrib::job_handler::JobHandler;
use sx_contracts::jobs::JobKind;
use sx_kernel::{Feature, FeatureKind, InstallError, Installer};
use sx_platform::fs::FileSystem;
use sx_platform::process::ProcessRunner;
use sx_tools_data::video::VideoThumbnailOptions;

/// Why a run did not produce a result although nothing went wrong.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// FFmpeg is not available; the window offers the download.
    Ffmpeg,
    /// The user stopped the run.
    Cancelled,
}

impl Refusal {
    /// The word the status helpers of `sx_tools_data` read.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ffmpeg => "ffmpeg",
            Self::Cancelled => "cancelled",
        }
    }
}

/// A run that did not finish.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// Not an error: a stop or a missing FFmpeg.
    Refused(Refusal),
    /// An error, with the sentence to show.
    Failed(String),
}

/// What the sheet is drawn from.
#[derive(Clone, Debug)]
pub struct SheetRequest {
    /// The frame files, in time order.
    pub frames: Vec<String>,
    /// The second of each frame, for the stamps.
    pub timestamps_seconds: Vec<u64>,
    /// The video details text when the header is on.
    pub info_text: Option<String>,
    /// The thumbnailer options (columns, padding, spacing, shadow, border, width, format).
    pub options: VideoThumbnailOptions,
    /// The video's file name.
    pub media_name: String,
}

/// Draws the combined sheet and returns the encoded image.
pub trait SheetComposer: Send + Sync {
    /// The encoded sheet, or why it could not be drawn.
    fn compose(&self, request: &SheetRequest) -> Result<Vec<u8>, String>;
}

/// The pieces the jobs use. Jobs do not receive the platform bundle yet, so the composition root hands them over.
pub struct VideoDeps {
    /// Files.
    pub fs: Arc<dyn FileSystem>,
    /// Starts FFmpeg.
    pub process: Arc<dyn ProcessRunner>,
    /// Finds FFmpeg.
    pub ffmpeg: Arc<dyn FfmpegLocator>,
    /// Draws the sheet.
    pub composer: Arc<dyn SheetComposer>,
    /// A number in `[0, 1)` for random frames.
    pub random: Arc<dyn Fn() -> f64 + Send + Sync>,
    /// Resolves `%variables%` in a custom output folder.
    pub expand: Arc<dyn Fn(&str) -> String + Send + Sync>,
}

/// The feature.
pub struct VideoTools {
    deps: Arc<VideoDeps>,
}

impl VideoTools {
    /// The video tools with their pieces.
    pub fn new(deps: VideoDeps) -> Self {
        Self { deps: Arc::new(deps) }
    }
}

impl Feature for VideoTools {
    fn id(&self) -> &'static str {
        "video_tools"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // The pieces first: commands read them from this slice
        ins.slice(false, VideoEnv::new(Arc::clone(&self.deps)))?;
        // The state the two windows read
        ins.slice(true, VideoState::default())?;
        commands::install_commands(ins)?;
        // The two jobs open their windows (the original's tool hotkeys)
        ins.job_handler(JobHandler {
            job: JobKind::VideoConverter,
            command: "video_tools.open_converter",
        })?;
        ins.job_handler(JobHandler {
            job: JobKind::VideoThumbnailer,
            command: "video_tools.open_thumbnailer",
        })
    }
}
