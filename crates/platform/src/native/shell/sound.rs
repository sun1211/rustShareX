//! `SoundPlayer`: the four built-in sounds and custom files, played by the OS player (`afplay`, `paplay`, PowerShell).
//!
//! Original: `SoundPlayer` in `TaskHelpers` (the sounds are the original `Resources/*.wav`).
//! Ported from: `$TS apps/desktop/src/main/adapters/sound-player.ts`. Deviation from the card text: `rodio` is not used
//! (it needs an audio device and ALSA headers to build; the OS players are always there and the call returns at once).
//! Built-in sounds are embedded in the binary and staged once into the cache folder, because the OS players read files.

use super::io_error;
use super::os::{self, Argv, Os};
use crate::error::{PlatformError, PlatformResult};
use crate::fs::FileSystem;
#[cfg(target_os = "macos")]
use crate::sound::SoundOutput;
use crate::sound::{Sound, SoundPlayer};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;

/// The built-in sounds by name (the `SoundName` of the original app).
const BUILTIN_SOUNDS: [(&str, &[u8]); 4] = [
    ("capture", include_bytes!("sounds/capture.wav")),
    ("task-completed", include_bytes!("sounds/task-completed.wav")),
    ("action-completed", include_bytes!("sounds/action-completed.wav")),
    ("error", include_bytes!("sounds/error.wav")),
];

/// Starts a player and returns without waiting for the sound to end.
pub type PlayerStart = dyn Fn(&Argv) -> PlatformResult<()> + Send + Sync;

/// Starts `argv` for real: the child is reaped on its own thread so playback never blocks the caller.
pub fn start_detached(argv: &Argv) -> PlatformResult<()> {
    let mut child = super::hide_console(&mut Command::new(&argv.program))
        .args(&argv.args)
        .envs(argv.env.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| io_error(&e, &argv.program))?;
    // The wait only collects the exit status (no zombie); nothing is reported from here
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// Plays sounds on this machine.
#[derive(Clone)]
pub struct NativeSoundPlayer {
    os: Os,
    cache: PathBuf,
    fs: Arc<dyn FileSystem>,
    start: Arc<PlayerStart>,
}

impl NativeSoundPlayer {
    /// The real player of the current OS; built-ins are staged under `cache/sounds`.
    pub fn new(cache: PathBuf, fs: Arc<dyn FileSystem>) -> Self {
        Self {
            os: Os::current(),
            cache,
            fs,
            start: Arc::new(start_detached),
        }
    }

    /// The argv of `os` handed to `start` (tests record them; nothing plays).
    pub fn with_starter(os: Os, cache: PathBuf, fs: Arc<dyn FileSystem>, start: Arc<PlayerStart>) -> Self {
        Self { os, cache, fs, start }
    }

    /// The staged file of a built-in sound, written when missing or when its size differs.
    fn stage(&self, name: &str) -> PlatformResult<PathBuf> {
        // Unknown names are NotFound, never a silent no-op
        let Some((_, bytes)) = BUILTIN_SOUNDS.iter().find(|(n, _)| *n == name) else {
            return Err(PlatformError::NotFound(format!("sound {name}")));
        };
        let file = self.cache.join("sounds").join(format!("{name}.wav"));
        // A matching size means the staged copy is the shipped one; anything else is rewritten
        let current = self.fs.stat(&file).map(|s| s.size).ok();
        // Missing or different size: stage again
        if current != u64::try_from(bytes.len()).ok() {
            self.fs.write_atomic(&file, bytes, false)?;
        }
        Ok(file)
    }
}

impl SoundPlayer for NativeSoundPlayer {
    fn play(&self, sound: &Sound) -> PlatformResult<()> {
        // Built-ins are staged files; custom files are used where they are
        let file = match sound {
            Sound::Builtin(name) => self.stage(name)?,
            // A custom file must exist and be a file
            Sound::File(path) => {
                require_file(path)?;
                path.clone()
            }
        };
        (self.start)(&os::play_file(self.os, &file))
    }

    /// The speakers of the Mac; Windows and Linux have no output yet (plan v8 N-01).
    #[cfg(target_os = "macos")]
    fn open_output(&self) -> PlatformResult<Box<dyn SoundOutput>> {
        let output = crate::native::macos::sound_output::QueueOutput::open()?;
        Ok(Box::new(output))
    }
}

/// `NotFound` unless `path` is an existing file.
fn require_file(path: &Path) -> PlatformResult<()> {
    match std::fs::metadata(path) {
        Ok(meta) if meta.is_file() => Ok(()),
        // A folder is not a sound
        Ok(_) => Err(PlatformError::Invalid(format!(
            "{} is not a file",
            path.display()
        ))),
        Err(e) => Err(io_error(&e, &path.display().to_string())),
    }
}
