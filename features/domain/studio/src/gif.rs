//! A GIF from the frames of the scene: the palette passes over a lossless file, and an optional pass that makes it smaller.
//!
//! Original: none (deviation X19, plan v8 U-42; the target of a tenth and 64 colours cited from `$RL`
//! `electron/ipc/export/gifOptimization.ts`).

use crate::export::ExportError;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use sx_contracts::cancel::Cancel;
use sx_ffmpeg::{GifInput, build_gif_args};
use sx_platform::error::PlatformError;
use sx_platform::fs::FileSystem;
use sx_platform::process::{ProcessRunner, SpawnRequest};
use sx_studio_model::smaller_gif;

/// How long the encoder may be silent before the user's Cancel is looked at.
const PATIENCE: Duration = Duration::from_millis(100);
/// The part of the bytes the smaller GIF aims at.
const TARGET: u64 = 10;
/// Colours of a full and of a smaller GIF.
const COLORS: (u32, u32) = (256, 64);
/// How often a smaller size is tried.
const TRIES: usize = 4;

/// How a GIF is written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GifLook {
    /// Start over at the end.
    pub looped: bool,
    /// Make it smaller afterwards.
    pub optimize: bool,
}

/// What the smaller GIF saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shrunk {
    /// Bytes of the full GIF.
    pub before: u64,
    /// Bytes of the file that stays.
    pub after: u64,
    /// The encoder failed and the full GIF was kept.
    pub failed: bool,
}

impl Shrunk {
    /// How much smaller, in whole per cent.
    pub fn percent(self) -> u64 {
        // An empty file saves nothing
        let saved = self.before.saturating_sub(self.after) * 100;
        saved.checked_div(self.before).unwrap_or(0)
    }
}

/// What the passes work with.
pub(crate) struct GifRun<'a> {
    pub runner: &'a Arc<dyn ProcessRunner>,
    pub fs: &'a dyn FileSystem,
    pub ffmpeg: &'a str,
    pub cancel: &'a dyn Cancel,
    /// The lossless file.
    pub video: &'a str,
    /// Its size.
    pub size: (u32, u32),
}

impl GifRun<'_> {
    /// Runs one pass.
    fn write(&self, gif: &GifInput) -> Result<(), ExportError> {
        let mut process = self.runner.spawn(SpawnRequest {
            program: self.ffmpeg.to_owned(),
            args: build_gif_args(gif),
            ..SpawnRequest::default()
        })?;
        // Until it has said everything
        loop {
            // The caller removes what is unfinished
            if self.cancel.is_cancelled() {
                process.kill_tree()?;
                return Err(ExportError::Cancelled);
            }
            // Its words are read again at the end
            match process.next_line(PATIENCE) {
                Ok(Some(_)) | Err(PlatformError::TimedOut) => {}
                Ok(None) => break,
                // The pipe itself broke
                Err(error) => return Err(error.into()),
            }
        }
        let ended = process.wait()?;
        // Anything but a clean end is a failure
        if ended.code == Some(0) {
            Ok(())
        } else {
            let said = String::from_utf8_lossy(&ended.stderr);
            Err(ExportError::Encoder(
                said.lines().last().unwrap_or_default().to_owned(),
            ))
        }
    }

    /// Bytes of a file.
    fn bytes(&self, path: &str) -> Result<u64, ExportError> {
        Ok(self.fs.stat(Path::new(path))?.size)
    }

    /// Writes the GIF to `output`. The smaller one takes its place only when it is smaller.
    pub fn run(&self, look: GifLook, output: &str) -> Result<Option<Shrunk>, ExportError> {
        let full = GifInput {
            input: self.video.to_owned(),
            size: None,
            colors: COLORS.0,
            dither: true,
            looped: look.looped,
            output: output.to_owned(),
        };
        self.write(&full)?;
        // As it is
        if !look.optimize {
            return Ok(None);
        }
        let before = self.bytes(output)?;
        // The encoder knows the format by the ending
        let trial = Path::new(output).with_extension("try.gif");
        let trial = trial.to_string_lossy().into_owned();
        let after = self.shrink(&full, &trial, before);
        let _ = self.fs.delete(Path::new(&trial));
        // A failed try leaves the full one; the user's Cancel ends everything
        match after {
            Ok(after) => Ok(Some(Shrunk {
                before,
                after,
                failed: false,
            })),
            Err(ExportError::Cancelled) => Err(ExportError::Cancelled),
            Err(_) => Ok(Some(Shrunk {
                before,
                after: self.bytes(output)?,
                failed: true,
            })),
        }
    }

    /// Tries fewer colours and then smaller sizes until a tenth of `before` is reached; answers the bytes of the file that stays.
    fn shrink(&self, full: &GifInput, trial: &str, before: u64) -> Result<u64, ExportError> {
        let target = before / TARGET;
        let mut kept = before;
        let mut size = self.size;
        // Each size is guessed from the bytes of the one before
        for _ in 0..TRIES {
            self.write(&GifInput {
                size: (size != self.size).then_some(size),
                colors: COLORS.1,
                dither: false,
                output: trial.to_owned(),
                ..full.clone()
            })?;
            let bytes = self.bytes(trial)?;
            // Never a larger file than before
            if bytes < kept {
                self.fs.rename(Path::new(trial), Path::new(&full.output))?;
                kept = bytes;
            }
            // Small enough, or as small as it may become
            let Some(next) = smaller_gif(size, bytes, target) else {
                break;
            };
            size = next;
        }
        Ok(kept)
    }
}
