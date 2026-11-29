//! The pure model of a screen recording: the recorder state machine, the plan decided before FFmpeg starts, the
//! media device catalog and the extra inputs (system audio, microphone, camera).
//!
//! Original: `ScreenRecordManager`, `ScreenRecorder`. Ported from: `$TS packages/core/src/features/recording/`.
#![forbid(unsafe_code)]

pub mod backend;
pub mod devices;
pub mod extras;
pub mod mac_screen;
pub mod options_model;
pub mod plan;
pub mod recorder_tray;
pub mod setup_bar;
pub mod state_machine;
pub mod windows;
