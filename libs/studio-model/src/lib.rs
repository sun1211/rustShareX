//! The Studio project: what the editor stores, how an old or damaged file is read, and how timeline time maps to the
//! recording.
//!
//! Original: none (deviation X19, plan v8). Spec: `Recordly-analysis.md` §5, requirements RL-AP-01 and RL-TL-02.
//! Clean-room (ADR 0025): field names, defaults and limits are cited from the spec, no source was copied.
#![forbid(unsafe_code)]

mod captions;
mod cursor;
mod frame;
mod mapping;
mod project;
mod read;
mod regions;
mod session;
mod webcam;
mod zoom;

pub use captions::{CaptionAnimation, CaptionCue, CaptionSettings, CaptionStyle, CaptionWord};
pub use cursor::{ClickEffect, CursorLook, CursorStyle, IdleHide};
pub use frame::{Crop, FrameLook, Padding, aspect_ratio_value};
pub use mapping::{
    clip_at, clips_to_trims, pack_gaps, source_to_timeline, timeline_duration, timeline_to_source,
    trims_to_clips,
};
pub use project::{Editor, PROJECT_VERSION, Project, ProjectError, SourceAudio, TrackSounds};
pub use regions::{
    Annotation, AnnotationKind, ArrowDirection, AudioRegion, Clip, Figure, Point, SPEEDS, Size, SpeedRegion,
    TextAlign, TextStyle, Trim,
};
pub use session::{CaptureSourceKind, SESSION_VERSION, SessionManifest};
pub use webcam::{TimeRange, Webcam, WebcamFrame, WebcamPosition, WebcamShape};
pub use zoom::{BlurTuning, Easing, FocusSpace, ZOOM_SCALES, ZoomFocus, ZoomMode, ZoomMotion, ZoomRegion};
