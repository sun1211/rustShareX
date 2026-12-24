//! Motion of a Studio video: where the drawn cursor and the camera are at a moment. Every answer depends on the moment only and
//! not on the frames asked for before, so a seek, the preview and the export agree.
//!
//! Original: none (deviation X19, plan v8 U-21 to U-26). Spec: `Recordly-analysis.md` §5.3; the numbers are cited from `$RL`
//! `videoPlayback/*.ts` (clean-room, ADR 0025).
#![forbid(unsafe_code)]

mod cursor;
mod cursor_loop;
mod follow;
mod idle;
mod replay;
mod spring;
mod track;
mod zoom;

pub use cursor::{Click, CursorPath, CursorPose};
pub use cursor_loop::way_back;
pub use follow::{Camera, CameraPath, Place, recentered, viewport_focus};
pub use idle::IdleTimes;
pub use spring::{Spring, SpringConfig};
pub use sx_cursor_telemetry::CursorShape;
pub use zoom::{Envelope, MAX_PROFILES, Profile, Profiles, eased};
