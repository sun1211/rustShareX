//! Events: immutable past-tense values emitted by committed commands (architect §7.8, convention §5).
//!
//! Original: none (new architecture). Fields cover what R4 needs; later cards add fields additively.

pub mod app;
pub mod capture;
pub mod editor;
pub mod history;
pub mod recording;
pub mod settings;
pub mod tasks;

/// Marker for event types; the kernel bus is generic over it.
pub trait Event: Send + Sync + 'static {}
