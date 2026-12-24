//! The Studio project: what the editor stores, how an old or damaged file is read, and how timeline time maps to the
//! recording.
//!
//! Original: none (deviation X19, plan v8). Spec: `Recordly-analysis.md` §5, requirements RL-AP-01 and RL-TL-02.
//! Clean-room (ADR 0025): field names, defaults and limits are cited from the spec, no source was copied.
#![forbid(unsafe_code)]

mod annotation;
mod audio;
mod caption_files;
mod captions;
mod copies;
mod cursor;
mod export_prefs;
mod frame;
mod history;
mod import_recordly;
mod mapping;
mod motion_presets;
mod placing;
mod project;
mod read;
mod regions;
mod sequence;
mod session;
mod source_audio;
mod speech;
mod speed;
mod style_presets;
mod suggest;
mod wallpaper;
mod webcam;
mod zoom;

pub use caption_files::{to_srt, to_vtt};
pub use captions::{CaptionAnimation, CaptionCue, CaptionSettings, CaptionStyle, CaptionWord, ShownCue};
pub use copies::CopiedBlock;
pub use cursor::{ClickEffect, CursorLook, CursorStyle, IdleHide};
pub use export_prefs::{
    EncodingMode, ExportFormat, ExportPrefs, GIF_FPS, GifSize, Resolution, VIDEO_FPS, is_side, smaller_gif,
    typed_size,
};
pub use frame::{Crop, FrameLook, Padding, aspect_ratio_value};
pub use history::{History, MAX_HISTORY, Selection, Snapshot};
pub use mapping::{
    Moment, clip_at, clips_to_trims, pack_gaps, source_to_timeline, timeline_duration, timeline_to_source,
    trims_to_clips,
};
pub use motion_presets::MotionPreset;
pub use placing::{Edge, MIN_BLOCK_MS, PlaceError, usual_length};
pub use project::{Editor, PROJECT_VERSION, Project, ProjectError, SourceAudio, TrackSounds};
pub use regions::{
    Annotation, AnnotationKind, ArrowDirection, AudioRegion, Clip, Figure, Point, SPEEDS, Size, SpeedRegion,
    TextAlign, TextStyle, Trim,
};
pub use sequence::Footage;
pub use session::{CaptureSourceKind, SESSION_VERSION, SessionManifest, SessionState, SourceName};
pub use speech::{parse_speech, restore_times, split_phrases, spoken_spans};
pub use speed::{effective_speed, output_duration, output_to_timeline, timeline_to_output};
pub use style_presets::{StylePreset, StylePresets};
pub use suggest::{SuggestStatus, Suggested, suggest_zooms};
pub use wallpaper::{GRADIENT_COLORS, Gradient, VIDEO_EXTENSIONS, Wallpaper};
pub use webcam::{TimeRange, Webcam, WebcamFrame, WebcamPosition, WebcamShape};
pub use zoom::{BlurTuning, Easing, FocusSpace, ZOOM_SCALES, ZoomFocus, ZoomMode, ZoomMotion, ZoomRegion};
