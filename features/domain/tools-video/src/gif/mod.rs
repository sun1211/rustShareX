//! The GIF tools (S-TOOL-18/19, F-T-22 maker, F-T-23 trimmer): make a GIF from images, and cut an animated GIF
//! losslessly or by re-encoding.
//!
//! Original: `GIFTrimmer`, `AnimatedGifCreator`. Ported from: `$TS packages/core/src/services/gif-tools-service.ts` with
//! `features/tools/{gif-maker,gif-trimmer}/`. The byte-level rules live in `sx_tools_data::gif`; the picture work sits
//! behind [`GifRaster`] until R3-03 lands. No UI here; the windows are a later card.

mod commands;

use crate::handles::{GifRaster, Hidden, RasterError};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex, OnceLock};
use sx_contracts::contrib::job_handler::JobHandler;
use sx_contracts::image::RgbaImage;
use sx_contracts::jobs::JobKind;
use sx_kernel::{Feature, FeatureKind, InstallError, Installer};
use sx_platform::fs::FileSystem;
use sx_tools_data::gif::{
    GifMakerStatus, GifTimeline, GifTrimStatus, ParsedGif, create_gif_timeline, frame_delay, parse_gif,
};

/// Message of a file that is not a GIF at all.
pub const NOT_A_GIF: &str = "This is not a valid animated GIF.";
/// Message of a GIF the trimmer cannot read (unsupported structure).
pub const UNSUPPORTED_GIF: &str = "This animated GIF cannot be opened.";

/// A GIF the trimmer has read: bytes, structure and (decoded on demand) the composited frames.
pub struct OpenedGif {
    /// Where it came from.
    pub path: String,
    /// The file.
    pub bytes: Vec<u8>,
    /// Its blocks and frames.
    pub parsed: ParsedGif,
    /// Frame start times.
    pub timeline: GifTimeline,
    /// Canvas width from the header.
    pub width: u32,
    /// Canvas height from the header.
    pub height: u32,
    frames: OnceLock<Result<Vec<RgbaImage>, RasterError>>,
}

impl OpenedGif {
    /// Parses `bytes`; the messages are the `$TS` service's.
    pub fn read(path: &str, bytes: Vec<u8>) -> Result<Self, &'static str> {
        // Unsupported structure and invalid files have their own messages.
        let parsed = parse_gif(&bytes).map_err(|e| match e {
            sx_tools_data::gif::GifTrimError::UnsupportedGif => UNSUPPORTED_GIF,
            sx_tools_data::gif::GifTrimError::InvalidGif
            | sx_tools_data::gif::GifTrimError::DependentFrame => NOT_A_GIF,
        })?;
        // The logical screen size sits in bytes 6..10, little endian.
        let size = |at: usize| {
            bytes
                .get(at..at + 2)
                .map_or(0, |b| u32::from(b[0]) | (u32::from(b[1]) << 8))
        };
        let timeline = create_gif_timeline(&parsed);
        Ok(Self {
            path: path.to_owned(),
            width: size(6),
            height: size(8),
            bytes,
            parsed,
            timeline,
            frames: OnceLock::new(),
        })
    }

    /// The composited frames, decoded once.
    pub fn frames(&self, raster: &dyn GifRaster) -> Result<&[RgbaImage], RasterError> {
        self.frames
            .get_or_init(|| raster.decode(&self.bytes))
            .as_ref()
            .map(Vec::as_slice)
            .map_err(Clone::clone)
    }

    /// The delay of a frame in centiseconds (at least 1).
    pub fn delay(&self, index: usize) -> u32 {
        frame_delay(&self.parsed, index)
    }
}

/// The handles of the GIF tools and what the jobs share. Reachable from the window through [`GifTools::handle`].
pub struct GifEnvData {
    /// Files.
    pub fs: Arc<dyn FileSystem>,
    /// Picture work.
    pub raster: Arc<dyn GifRaster>,
    /// The newest run that was stopped.
    pub stopped: AtomicU64,
    /// The GIF the trimmer has open.
    pub opened: Mutex<Option<Arc<OpenedGif>>>,
    /// The frames of the last maker preview, as PNG bytes.
    pub preview: Mutex<Vec<Vec<u8>>>,
}

impl GifEnvData {
    /// The PNG of frame `index` of the open GIF; `None` without an open GIF or for an index out of range
    /// (`frame(index)` of the `$TS` service).
    pub fn frame(&self, index: usize) -> Option<Vec<u8>> {
        // A poisoned lock means a job panicked: show no picture.
        let opened = self.opened.lock().ok()?.clone()?;
        let frames = opened.frames(self.raster.as_ref()).ok()?;
        self.raster.png(frames.get(index)?).ok()
    }

    /// The frames of the last preview.
    pub fn preview_frames(&self) -> Vec<Vec<u8>> {
        self.preview.lock().map(|p| p.clone()).unwrap_or_default()
    }
}

/// Holds [`GifEnvData`] in a slice so commands can reach it. Never written.
pub type GifEnv = Hidden<GifEnvData>;

/// The trimmer's status line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TrimStatusView {
    /// Nothing happened yet.
    Idle,
    /// A cut is running.
    Saving,
    /// The cut is written.
    Saved,
    /// The user stopped it.
    Cancelled,
    /// It did not happen.
    Failed {
        /// Why.
        message: String,
    },
}

impl From<GifTrimStatus> for TrimStatusView {
    fn from(status: GifTrimStatus) -> Self {
        match status {
            GifTrimStatus::Idle => Self::Idle,
            GifTrimStatus::Saving => Self::Saving,
            GifTrimStatus::Saved { .. } => Self::Saved,
            GifTrimStatus::Cancelled => Self::Cancelled,
            GifTrimStatus::Failed { message } => Self::Failed { message },
        }
    }
}

/// The maker's status line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MakerStatusView {
    /// Nothing happened yet.
    Idle,
    /// The GIF is being made.
    Creating,
    /// The GIF is written.
    Created,
    /// It did not happen.
    Failed {
        /// Why.
        message: String,
    },
}

impl From<GifMakerStatus> for MakerStatusView {
    fn from(status: GifMakerStatus) -> Self {
        match status {
            GifMakerStatus::Idle => Self::Idle,
            GifMakerStatus::Creating => Self::Creating,
            GifMakerStatus::Created { .. } => Self::Created,
            GifMakerStatus::Failed { message } => Self::Failed { message },
        }
    }
}

/// What the two GIF windows show. Paths are user content and stay out of `state.inspect`.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GifState {
    /// Trimmer: the GIF to cut.
    #[serde(skip)]
    pub source: Option<String>,
    /// Trimmer: where the cut goes.
    #[serde(skip)]
    pub trim_output: String,
    /// Trimmer: start of every frame in centiseconds plus the total as the last entry.
    #[serde(skip)]
    pub starts: Vec<u32>,
    /// Trimmer: a GIF is open.
    pub opened: bool,
    /// Trimmer: frames in the GIF.
    pub frame_count: usize,
    /// Trimmer: length in seconds.
    pub duration: f64,
    /// Trimmer: canvas size.
    pub width: u32,
    /// Trimmer: canvas size.
    pub height: u32,
    /// Trimmer: first frame kept.
    pub first: usize,
    /// Trimmer: one past the last frame kept.
    pub end_exclusive: usize,
    /// Trimmer: redraw the frames instead of copying the blocks.
    pub reencode: bool,
    /// Trimmer: a cut is running.
    pub trimming: bool,
    /// Trimmer: progress of the cut, 0..=100.
    pub percent: f64,
    /// Trimmer: the status line.
    pub trim_status: TrimStatusView,
    /// Counts opens and cuts; an answer of an older one is ignored.
    pub generation: u64,
    /// Maker: the images in order.
    #[serde(skip)]
    pub images: Vec<String>,
    /// Maker: how many images are listed.
    pub image_count: usize,
    /// Maker: where the GIF goes.
    #[serde(skip)]
    pub maker_output: String,
    /// Maker: delay between frames in milliseconds.
    pub delay: i64,
    /// Maker: loop forever or play the repeat count.
    pub looped: bool,
    /// Maker: repeat count.
    pub repeat_count: i64,
    /// Maker: frames of the last preview.
    pub preview_count: usize,
    /// Maker: a GIF is being made.
    pub creating: bool,
    /// Maker: the status line.
    pub maker_status: MakerStatusView,
    /// How many times the trimmer window was asked to open (`AnimatedGifTrimmer` job).
    pub window_opens: u64,
    /// How many times the maker window was asked to open (`gif_tools.open_maker`).
    pub maker_opens: u64,
}

impl Default for GifState {
    fn default() -> Self {
        Self {
            source: None,
            trim_output: String::new(),
            starts: Vec::new(),
            opened: false,
            frame_count: 0,
            duration: 0.0,
            width: 0,
            height: 0,
            first: 0,
            end_exclusive: 0,
            reencode: false,
            trimming: false,
            percent: 0.0,
            trim_status: TrimStatusView::Idle,
            generation: 0,
            images: Vec::new(),
            image_count: 0,
            maker_output: String::new(),
            // The maker's defaults (the original's form): 100 ms, looping forever.
            delay: 100,
            looped: true,
            repeat_count: 0,
            preview_count: 0,
            creating: false,
            maker_status: MakerStatusView::Idle,
            window_opens: 0,
            maker_opens: 0,
        }
    }
}

/// The feature.
pub struct GifTools {
    env: Arc<GifEnvData>,
}

impl GifTools {
    /// The GIF tools on the platform's files and a raster implementation.
    pub fn new(fs: Arc<dyn FileSystem>, raster: Arc<dyn GifRaster>) -> Self {
        Self {
            env: Arc::new(GifEnvData {
                fs,
                raster,
                stopped: AtomicU64::new(0),
                opened: Mutex::new(None),
                preview: Mutex::new(Vec::new()),
            }),
        }
    }

    /// What the windows use to fetch frame and preview pictures.
    pub fn handle(&self) -> Arc<GifEnvData> {
        Arc::clone(&self.env)
    }
}

impl Feature for GifTools {
    fn id(&self) -> &'static str {
        "gif_tools"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // The handles first: commands read them from this slice.
        ins.slice(false, Hidden(Arc::clone(&self.env)))?;
        ins.slice(true, GifState::default())?;
        commands::install(ins)?;
        // The `AnimatedGifTrimmer` job opens the trimmer window.
        ins.job_handler(JobHandler {
            job: JobKind::AnimatedGifTrimmer,
            command: "gif_tools.open_window",
        })
    }
}

/// The folder part of a path as a `PathBuf`; empty when there is none.
pub(crate) fn folder_of(path: &str) -> PathBuf {
    std::path::Path::new(path)
        .parent()
        .map_or_else(PathBuf::new, std::path::Path::to_path_buf)
}
