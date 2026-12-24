//! The manifest of a recording session: which files belong together (`Recordly-analysis.md` §5.1).

use crate::frame::Padding;
use crate::read::{overlay, round_ms};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Version written into the manifest; version 1 is read too.
pub const SESSION_VERSION: u32 = 2;
/// Space around a recorded window, so that it sits on the background.
const WINDOW_PADDING: f64 = 25.0;

/// What was recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CaptureSourceKind {
    /// A display or an area.
    #[default]
    Screen,
    /// A window.
    Window,
}

impl CaptureSourceKind {
    /// The padding a new project starts with.
    pub fn default_padding(self) -> Padding {
        // A screen fills the canvas
        match self {
            Self::Screen => Padding::default(),
            Self::Window => Padding::all(WINDOW_PADDING),
        }
    }
}

/// The files of one session; the names are relative to the folder of the manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionManifest {
    /// 1 or 2.
    pub version: u32,
    /// The screen recording.
    pub video_file_name: String,
    /// The webcam recording.
    pub webcam_file_name: Option<String>,
    /// How much later than the screen the webcam started.
    #[serde(deserialize_with = "round_ms")]
    pub time_offset_ms: i64,
    /// What was recorded.
    pub capture_source_kind: CaptureSourceKind,
}

impl Default for SessionManifest {
    fn default() -> Self {
        Self {
            version: SESSION_VERSION,
            video_file_name: String::new(),
            webcam_file_name: None,
            time_offset_ms: 0,
            capture_source_kind: CaptureSourceKind::Screen,
        }
    }
}

impl SessionManifest {
    /// Where the manifest of a video lives: `<name>.session.json` in the same folder.
    pub fn path_for(video: &str) -> String {
        std::path::Path::new(video)
            .with_extension("session.json")
            .to_string_lossy()
            .into_owned()
    }

    /// Reads a manifest; `None` when it is not JSON, has another version or names no video.
    pub fn from_json(text: &str) -> Option<Self> {
        let manifest: Self = overlay(&serde_json::from_str::<Value>(text).ok()?);
        ((1..=SESSION_VERSION).contains(&manifest.version) && !manifest.video_file_name.is_empty())
            .then_some(manifest)
    }

    /// The text of the file.
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }
}
