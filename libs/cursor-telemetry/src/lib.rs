//! Cursor telemetry of a Studio recording: the samples, the `<video>.cursor.json` file (version 2), the recording clock
//! that leaves pauses out, and the sample limit.
//!
//! Original: none (deviation X19, plan v8). Spec: `Recordly-analysis.md` §5.2, requirements RL-REC-03 and RL-REC-04.
//! Clean-room (ADR 0025): written from the spec and its constants, no source was copied.
#![forbid(unsafe_code)]

mod append;
mod clock;
mod file;
mod press;
mod sample;

pub use append::append;
pub use clock::PauseClock;
pub use file::{TelemetryError, from_json, from_lines, telemetry_path, to_json, to_lines};
pub use press::{Press, presses};
pub use sample::{CursorShape, Interaction, Sample, SampleLog, map_button, normalize};

/// Version written into the file.
pub const TELEMETRY_VERSION: u32 = 2;
/// Time between two position samples.
pub const SAMPLE_INTERVAL_MS: u64 = 33;
/// Most pointer samples of one recording: one hour at 30 per second.
pub const MAX_POINTER_SAMPLES: usize = 108_000;
