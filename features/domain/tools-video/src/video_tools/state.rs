//! What the converter and thumbnailer windows read. Paths and ffmpeg messages are user content, so they are not
//! serialised (convention §13); `state.inspect` shows the status word and the progress only.

use crate::video_tools::VideoDeps;
use serde::{Serialize, Serializer};
use std::sync::{Arc, Mutex, PoisonError};
use sx_contracts::cancel::CancelToken;

/// The deps and the cancel tokens of the two jobs. Never written.
#[derive(Clone)]
pub struct VideoEnv(pub Arc<Inner>);

/// What [`VideoEnv`] holds.
pub struct Inner {
    /// The pieces the jobs use.
    pub deps: Arc<VideoDeps>,
    /// Token of the running conversion.
    pub convert_cancel: Mutex<CancelToken>,
    /// Token of the running thumbnail job.
    pub thumbnails_cancel: Mutex<CancelToken>,
}

impl VideoEnv {
    /// An env over these deps.
    pub fn new(deps: Arc<VideoDeps>) -> Self {
        Self(Arc::new(Inner {
            deps,
            convert_cancel: Mutex::default(),
            thumbnails_cancel: Mutex::default(),
        }))
    }
}

/// Replaces the token in a slot with a fresh one and returns it.
pub fn fresh_token(slot: &Mutex<CancelToken>) -> CancelToken {
    let token = CancelToken::default();
    // A poisoned lock still holds a usable slot
    *slot.lock().unwrap_or_else(PoisonError::into_inner) = token.clone();
    token
}

/// The token in a slot.
pub fn current_token(slot: &Mutex<CancelToken>) -> CancelToken {
    slot.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

impl Serialize for VideoEnv {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Nothing in the handles is worth showing
        serializer.serialize_unit()
    }
}

/// One window's job.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobView {
    /// `idle`, `running`, `stopping`, `done`, `stopped`, `cancelled`, `failed` or `noffmpeg`.
    pub status: &'static str,
    /// Percent, 0..=100.
    pub progress: u32,
    /// Generation of the newest run; an older completion is ignored.
    pub generation: u64,
    /// The files the run produced (paths, so not inspectable).
    #[serde(skip)]
    pub files: Vec<String>,
    /// The failure sentence (it may quote a path, so not inspectable).
    #[serde(skip)]
    pub message: Option<String>,
}

impl JobView {
    /// Starts a run: running, no progress, a new generation. Returns the generation.
    pub fn begin(&mut self) -> u64 {
        // A new run counts up so older answers can be told apart
        self.generation += 1;
        self.status = "running";
        // Nothing done yet
        self.progress = 0;
        self.files.clear();
        self.message = None;
        self.generation
    }

    /// Whether a run is going (a stop request keeps it running until the job ends).
    pub fn is_running(&self) -> bool {
        matches!(self.status, "running" | "stopping")
    }
}

/// The video tools' state.
#[derive(Clone, Debug, Default, Serialize)]
pub struct VideoState {
    /// The converter window.
    pub converter: JobView,
    /// The thumbnailer window.
    pub thumbnailer: JobView,
    /// How often the converter window was asked to open (a job or the menu).
    pub converter_opens: u64,
    /// The video the newest open request named (a path is user content, so it stays out of `state.inspect`).
    #[serde(skip)]
    pub converter_file: Option<String>,
    /// How often the thumbnailer window was asked to open.
    pub thumbnailer_opens: u64,
}
