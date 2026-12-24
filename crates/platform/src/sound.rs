//! `SoundPlayer`: built-in or custom sound (architect §7.11). Original: `SoundPlayer` in `TaskHelpers`.

use crate::error::{PlatformError, PlatformResult};
use std::path::PathBuf;

/// What to play.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sound {
    /// One of the sounds that ship with the app, by name (`capture`, `taskCompleted`, `error`).
    Builtin(String),
    /// A user file.
    File(PathBuf),
}

/// A running output for raw PCM: signed 16-bit little-endian stereo, 48 kHz. Dropping it is silence at once.
pub trait SoundOutput: Send {
    /// Takes all of `pcm`. Once it is started it waits while enough for a moment is still to be played.
    fn write(&mut self, pcm: &[u8]) -> PlatformResult<()>;
    /// What was written is heard from now on.
    fn start(&mut self) -> PlatformResult<()>;
}

/// Plays sounds without blocking the caller for their length.
pub trait SoundPlayer: Send + Sync {
    /// Starts `sound`; `NotFound` for an unknown built-in or a missing file.
    fn play(&self, sound: &Sound) -> PlatformResult<()>;
    /// Opens the speakers for sound that is made while it plays; `Unsupported` where that is not built.
    fn open_output(&self) -> PlatformResult<Box<dyn SoundOutput>> {
        Err(PlatformError::Unsupported("sound.output"))
    }
}
