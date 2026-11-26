//! The video trimmer (S-TOOL-15, F-T-19): pick a range of a video and cut it into a new file, never over the source.
//!
//! Original: `VideoTrimmerForm` + `VideoTrimmerService`. Ported from: `$TS packages/core/src/services/video-tools-service.ts`
//! (`probe`, `trim`) and `features/tools/video-trimmer/{plan,model}.ts`. The pure rules live in `sx_tools_data::video`.
//! No UI here; the window is a later card.

mod commands;

use crate::handles::{FfmpegDeps, Hidden};
use serde::Serialize;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use sx_contracts::contrib::job_handler::JobHandler;
use sx_contracts::jobs::JobKind;
use sx_kernel::{Feature, FeatureKind, InstallError, Installer};
use sx_tools_data::video::{TrimStatus, format_trim_time};

pub use commands::TimeField;

/// The services the cut needs plus the stop mark the jobs poll.
pub struct TrimmerEnvData {
    /// FFmpeg, files and the process runner.
    pub deps: FfmpegDeps,
    /// The newest run that was stopped; a job of that run or older drops its result and its temporary file.
    pub stopped: AtomicU64,
}

/// Holds [`TrimmerEnvData`] in a slice so commands can reach it (`Command::run` has no `self`). Never written.
pub type TrimmerEnv = Hidden<TrimmerEnvData>;

/// What the status line shows (`TrimStatus` of the plan, in a form `state.inspect` may show).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TrimmerStatus {
    /// Nothing happened yet.
    Idle,
    /// A cut is running.
    Saving,
    /// The cut is in place.
    Saved,
    /// The user stopped it.
    Cancelled,
    /// FFmpeg is missing (the download was declined).
    NoFfmpeg,
    /// The cut did not happen; `message` says why (a refusal key or FFmpeg's last error line).
    Failed {
        /// Why.
        message: String,
    },
}

impl From<TrimStatus> for TrimmerStatus {
    fn from(status: TrimStatus) -> Self {
        match status {
            TrimStatus::Idle => Self::Idle,
            TrimStatus::Saving => Self::Saving,
            TrimStatus::Saved { .. } => Self::Saved,
            TrimStatus::Cancelled => Self::Cancelled,
            TrimStatus::NoFfmpeg => Self::NoFfmpeg,
            TrimStatus::Failed { message } => Self::Failed { message },
        }
    }
}

/// What the trimmer window shows. Paths are user content: they stay out of `state.inspect`.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrimmerState {
    /// The opened video.
    #[serde(skip)]
    pub input: Option<String>,
    /// Where the cut goes.
    #[serde(skip)]
    pub output: String,
    /// The suggestion the output still equals (a changed `precise` re-suggests only an untouched output).
    #[serde(skip)]
    pub suggested_output: String,
    /// A video is open.
    pub opened: bool,
    /// Length of the video in seconds.
    pub duration: f64,
    /// Selected start in seconds.
    pub start: f64,
    /// Selected end in seconds.
    pub end: f64,
    /// The start field's text (`mm:ss.mmm`).
    pub start_text: String,
    /// The end field's text.
    pub end_text: String,
    /// Re-encode to MP4 for a frame-accurate cut instead of copying streams.
    pub precise: bool,
    /// A cut is running.
    pub running: bool,
    /// Progress of the cut, 0..=100.
    pub percent: f64,
    /// The status line.
    pub status: TrimmerStatus,
    /// Counts opens and starts; an answer of an older one is ignored.
    pub generation: u64,
    /// How many times the window was asked to open (`VideoTrimmer` job).
    pub window_opens: u64,
}

impl Default for TrimmerState {
    fn default() -> Self {
        Self {
            input: None,
            output: String::new(),
            suggested_output: String::new(),
            opened: false,
            duration: 0.0,
            start: 0.0,
            end: 0.0,
            start_text: format_trim_time(0.0),
            end_text: format_trim_time(0.0),
            precise: false,
            running: false,
            percent: 0.0,
            status: TrimmerStatus::Idle,
            generation: 0,
            window_opens: 0,
        }
    }
}

/// The feature.
pub struct VideoTrimmer {
    env: Arc<TrimmerEnvData>,
}

impl VideoTrimmer {
    /// The trimmer on the given FFmpeg handles.
    pub fn new(deps: FfmpegDeps) -> Self {
        Self {
            env: Arc::new(TrimmerEnvData {
                deps,
                stopped: AtomicU64::new(0),
            }),
        }
    }
}

impl Feature for VideoTrimmer {
    fn id(&self) -> &'static str {
        "video_trimmer"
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
        ins.slice(true, TrimmerState::default())?;
        commands::install(ins)?;
        // The `VideoTrimmer` job opens the window (the original's tool hotkey).
        ins.job_handler(JobHandler {
            job: JobKind::VideoTrimmer,
            command: "video_trimmer.open_window",
        })
    }
}
