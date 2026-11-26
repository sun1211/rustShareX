//! `SoundPlayer`: built-in or custom sound (architect §7.11). Original: `SoundPlayer` in `TaskHelpers`.

use crate::error::PlatformResult;
use std::path::PathBuf;

/// What to play.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sound {
    /// One of the sounds that ship with the app, by name (`capture`, `taskCompleted`, `error`).
    Builtin(String),
    /// A user file.
    File(PathBuf),
}

/// Plays sounds without blocking the caller for their length.
pub trait SoundPlayer: Send + Sync {
    /// Starts `sound`; `NotFound` for an unknown built-in or a missing file.
    fn play(&self, sound: &Sound) -> PlatformResult<()>;
}
