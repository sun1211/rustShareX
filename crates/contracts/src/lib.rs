//! L0 contracts: ids, origins, capabilities, job catalog, flags, events and shared slices (types and constants only).
//!
//! Original: the shared types of `ShareX.HelpersLib` and `ShareX.ScreenCaptureLib`.
//! Ported from: $TS packages/contracts/src/ (filled by card R1-01).
#![forbid(unsafe_code)]

pub mod cancel;
pub mod capabilities;
pub mod contrib;
pub mod cursor;
pub mod events;
pub mod flags;
pub mod ids;
pub mod image;
pub mod jobs;
pub mod message;
pub mod origin;
pub mod os;
pub mod shared;
