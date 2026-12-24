//! The project file `<name>.sxstudio` (ADR 0025 D6).

use crate::captions::{CaptionCue, CaptionSettings};
use crate::cursor::CursorLook;
use crate::frame::FrameLook;
use crate::mapping::pack_gaps;
use crate::read::overlay;
use crate::regions::{Annotation, AudioRegion, Clip, SpeedRegion, Trim};
use crate::webcam::Webcam;
use crate::zoom::{ZoomMotion, ZoomRegion};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Version written into the file.
pub const PROJECT_VERSION: u32 = 1;

/// Why a project file could not be opened.
#[derive(Debug, thiserror::Error)]
pub enum ProjectError {
    /// The text is not JSON.
    #[error("the project is not valid JSON")]
    Json(#[from] serde_json::Error),
    /// There is no recording to open.
    #[error("the project names no recording")]
    NoVideo,
}

/// Sound of one track of the recording.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SourceAudio {
    /// 0 (silent) to 1.
    pub volume: f64,
    /// Bring it to a common loudness.
    pub normalize: bool,
}

impl Default for SourceAudio {
    fn default() -> Self {
        Self {
            volume: 1.0,
            normalize: false,
        }
    }
}

/// Track name (`system`, `mic`) to its sound.
pub type TrackSounds = BTreeMap<String, SourceAudio>;

/// Everything the editor changes. In the file all groups share one object, as in the spec.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Editor {
    /// Background, padding, corners, crop, ratio.
    #[serde(flatten)]
    pub frame: FrameLook,
    /// Camera movement.
    #[serde(flatten)]
    pub zoom_motion: ZoomMotion,
    /// The cursor.
    #[serde(flatten)]
    pub cursor: CursorLook,
    /// The recording on the timeline.
    #[serde(rename = "clipRegions")]
    pub clips: Vec<Clip>,
    /// Zooms.
    #[serde(rename = "zoomRegions")]
    pub zooms: Vec<ZoomRegion>,
    /// Speed changes.
    #[serde(rename = "speedRegions")]
    pub speeds: Vec<SpeedRegion>,
    /// Texts, pictures, arrows, blurred areas.
    #[serde(rename = "annotationRegions")]
    pub annotations: Vec<Annotation>,
    /// Imported sounds.
    #[serde(rename = "audioRegions")]
    pub audio: Vec<AudioRegion>,
    /// Captions.
    #[serde(rename = "autoCaptions")]
    pub captions: Vec<CaptionCue>,
    /// Look of the captions.
    #[serde(rename = "autoCaptionSettings")]
    pub caption_settings: CaptionSettings,
    /// The webcam bubble.
    pub webcam: Webcam,
    /// Sound of the recording per clip.
    pub source_audio_track_settings_by_clip: BTreeMap<String, TrackSounds>,
    /// Sound of the recording for clips without their own.
    pub default_source_audio_track_settings: TrackSounds,
    /// Removed parts of an old project; they become clips once the length of the recording is known.
    #[serde(rename = "trimRegions", skip_serializing_if = "Vec::is_empty")]
    pub legacy_trims: Vec<Trim>,
}

impl Editor {
    /// Reads the editor object; whatever is missing or damaged gets its default.
    pub fn from_value(editor: &Value) -> Self {
        let clips = pack_gaps(&Clip::read_all(editor));
        let sounds = |key: &str| editor.get(key).cloned().unwrap_or(Value::Null);
        let mut by_clip: BTreeMap<String, TrackSounds> =
            serde_json::from_value(sounds("sourceAudioTrackSettingsByClip")).unwrap_or_default();
        // Sounds of clips that are gone are of no use
        by_clip.retain(|id, _| clips.iter().any(|clip| clip.id == *id));
        Self {
            frame: FrameLook::read(editor),
            zoom_motion: ZoomMotion::read(editor),
            cursor: CursorLook::read(editor),
            zooms: ZoomRegion::read_all(editor),
            speeds: SpeedRegion::read_all(editor),
            annotations: Annotation::read_all(editor),
            audio: AudioRegion::read_all(editor),
            captions: CaptionCue::read_all(editor),
            caption_settings: CaptionSettings::read(editor),
            webcam: Webcam::read(editor),
            source_audio_track_settings_by_clip: by_clip,
            default_source_audio_track_settings: serde_json::from_value(sounds(
                "defaultSourceAudioTrackSettings",
            ))
            .unwrap_or_default(),
            legacy_trims: crate::read::items(editor, "trimRegions"),
            clips,
        }
    }
}

/// A project file.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Project {
    /// Unique name of the project.
    pub project_id: String,
    /// The recording.
    pub video_path: String,
    /// The edits.
    pub editor: Editor,
    /// Undo steps as stored; read by the history.
    pub history: Option<Value>,
    /// The length of the recording, by which a moved one is known again; 0 when the file does not say.
    pub source_ms: i64,
}

/// The parts of the file outside `editor`.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Head {
    project_id: String,
    video_path: String,
    /// An addition of this app; other readers skip it.
    source_duration_ms: i64,
}

impl Project {
    /// Reads a project file. Only text that is not JSON or names no recording is refused.
    ///
    /// # Errors
    /// [`ProjectError`].
    pub fn from_json(text: &str) -> Result<Self, ProjectError> {
        let root: Value = serde_json::from_str(text)?;
        let head: Head = overlay(&root);
        // Without a recording there is nothing to edit
        if head.video_path.is_empty() {
            return Err(ProjectError::NoVideo);
        }
        Ok(Self {
            project_id: head.project_id,
            video_path: head.video_path,
            editor: Editor::from_value(root.get("editor").unwrap_or(&Value::Null)),
            history: root.get("history").filter(|history| !history.is_null()).cloned(),
            source_ms: head.source_duration_ms.max(0),
        })
    }

    /// The text of the file.
    ///
    /// # Errors
    /// [`ProjectError::Json`] when a value cannot be written as JSON.
    pub fn to_json(&self) -> Result<String, ProjectError> {
        let mut root = json!({
            "version": PROJECT_VERSION,
            "projectId": self.project_id,
            "videoPath": self.video_path,
            "editor": serde_json::to_value(&self.editor)?,
        });
        // Known once the recording was open
        if let (1.., Some(root)) = (self.source_ms, root.as_object_mut()) {
            root.insert("sourceDurationMs".into(), self.source_ms.into());
        }
        // A project without undo steps has no history key
        if let (Some(history), Some(root)) = (&self.history, root.as_object_mut()) {
            root.insert("history".into(), history.clone());
        }
        Ok(serde_json::to_string_pretty(&root)?)
    }
}
