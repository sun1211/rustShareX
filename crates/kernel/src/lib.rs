//! L2 kernel: command registry, store, dispatcher, jobs, effects, event bus, undo and i18n (filled by cards R1-03..R1-08).
//!
//! Original: none (new architecture, architect §4).
#![forbid(unsafe_code)]

pub mod error;
pub mod message;
pub mod redact;
