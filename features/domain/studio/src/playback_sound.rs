//! The sound of the preview: FFmpeg mixes it from the playhead on, a thread hands it to the speakers (RL-LK-14).
//!
//! Original: none (deviation X19, plan v8 N-01).

use std::io::Read;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;
use sx_ffmpeg::{ExportSound, build_playback_args};
use sx_platform::PlatformError;
use sx_platform::process::{PipedProcess, ProcessRunner, SpawnRequest};
use sx_platform::sound::SoundPlayer;

/// FFmpeg mixes parts of this length, so that a long recording needs neither much memory nor a long start.
const PART_MS: i64 = 60_000;
/// Bytes of one millisecond: 48 values, two channels, 16 bits.
const BYTES_PER_MS: usize = 48 * 4;
/// The speakers get this much at a time.
const CHUNK: usize = 100 * BYTES_PER_MS;
/// So many chunks are with the speakers before they start.
const AHEAD: usize = 3;
/// The picture waits at most this long for the sound; after that it plays without.
const PATIENCE: Duration = Duration::from_secs(3);

/// What is played: `sound` from `from_ms` to `to_ms` of the finished video.
pub(crate) struct SoundPart {
    /// All of the sound.
    pub sound: ExportSound,
    /// The beginning.
    pub from_ms: i64,
    /// The end.
    pub to_ms: i64,
}

/// How far a playback is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// FFmpeg and the speakers are being started.
    Preparing,
    /// The first sound is with the speakers.
    Ready,
    /// It is heard.
    Running,
    /// Nobody wants it any more, or it could not be made.
    Over,
}

/// What the playback and its thread share.
struct Shared {
    stage: Mutex<Stage>,
    changed: Condvar,
}

impl Shared {
    fn stage(&self) -> Stage {
        *self.stage.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Goes on to `stage`; what is over stays over.
    fn set(&self, stage: Stage) {
        let mut now = self.stage.lock().unwrap_or_else(PoisonError::into_inner);
        // A stop has the last word
        if *now != Stage::Over {
            *now = stage;
        }
        drop(now);
        self.changed.notify_all();
    }

    /// Waits while it is in `stage`, at most [`PATIENCE`] when `limited`, and answers the next one.
    fn wait_while(&self, stage: Stage, limited: bool) -> Stage {
        let now = self.stage.lock().unwrap_or_else(PoisonError::into_inner);
        let is_same = |now: &mut Stage| *now == stage;
        // Only the picture gives up
        if limited {
            let waited = self.changed.wait_timeout_while(now, PATIENCE, is_same);
            *waited.unwrap_or_else(PoisonError::into_inner).0
        } else {
            let waited = self.changed.wait_while(now, is_same);
            *waited.unwrap_or_else(PoisonError::into_inner)
        }
    }
}

/// A playback that is heard until it is dropped.
pub(crate) struct PlayingSound {
    shared: Arc<Shared>,
}

impl PlayingSound {
    /// Gets everything ready on a thread; [`Self::start`] lets it be heard. `None` when no thread can be started.
    pub fn prepare(
        runner: &Arc<dyn ProcessRunner>,
        speaker: &Arc<dyn SoundPlayer>,
        ffmpeg: &str,
        part: SoundPart,
    ) -> Option<Self> {
        let shared = Arc::new(Shared {
            stage: Mutex::new(Stage::Preparing),
            changed: Condvar::new(),
        });
        let mix = Mix {
            runner: Arc::clone(runner),
            ffmpeg: ffmpeg.to_owned(),
            part,
        };
        let (speaker, thread_shared) = (Arc::clone(speaker), Arc::clone(&shared));
        std::thread::Builder::new()
            .name("studio-sound".into())
            .spawn(move || {
                // A preview without sound is better than none, so an error only ends the sound
                let _ = play(&mix, &*speaker, &thread_shared);
                thread_shared.set(Stage::Over);
            })
            .ok()?;
        Some(Self { shared })
    }

    /// It is heard from now on; waits until it can be.
    pub fn start(&self) {
        // Too late: it would not fit the picture any more
        if self.shared.wait_while(Stage::Preparing, true) == Stage::Ready {
            self.shared.set(Stage::Running);
        } else {
            self.shared.set(Stage::Over);
        }
    }
}

impl Drop for PlayingSound {
    fn drop(&mut self) {
        self.shared.set(Stage::Over);
    }
}

/// Where the sound comes from.
struct Mix {
    runner: Arc<dyn ProcessRunner>,
    ffmpeg: String,
    part: SoundPart,
}

/// A part that FFmpeg mixes: its length in bytes, and the process unless it is silent.
struct Part {
    bytes: usize,
    process: Option<PipedProcess>,
}

impl Mix {
    /// Starts the part at `from_ms`; `None` behind the end.
    fn begin(&self, from_ms: i64) -> Result<Option<Part>, PlatformError> {
        let length = (self.part.to_ms - from_ms).min(PART_MS);
        // The end of the video
        if length <= 0 {
            return Ok(None);
        }
        let args = build_playback_args(&self.part.sound, from_ms, length);
        let start = |args| {
            self.runner.spawn_piped(SpawnRequest {
                program: self.ffmpeg.clone(),
                args,
                ..SpawnRequest::default()
            })
        };
        Ok(Some(Part {
            bytes: usize::try_from(length).unwrap_or(0) * BYTES_PER_MS,
            process: args.map(start).transpose()?,
        }))
    }
}

impl Part {
    /// The next bytes, at most [`CHUNK`]; empty at the end. What FFmpeg does not deliver is silence, so that the rest stays in time.
    fn next(&mut self) -> Vec<u8> {
        let size = self.bytes.min(CHUNK);
        let mut pcm = Vec::with_capacity(size);
        // Without a process the part is silent
        if let Some(process) = &mut self.process {
            let _ = process.stdout.by_ref().take(size as u64).read_to_end(&mut pcm);
        }
        pcm.resize(size, 0);
        self.bytes -= size;
        pcm
    }
}

/// Plays `mix` until its end or until nobody wants it. The end of the speakers is that of the playback: what they still hold is heard.
fn play(mix: &Mix, speaker: &dyn SoundPlayer, shared: &Shared) -> Result<(), PlatformError> {
    let mut output = speaker.open_output()?;
    let mut from_ms = mix.part.from_ms;
    let mut part = mix.begin(from_ms)?;
    let mut written = 0;
    // Part after part
    while let Some(mut now) = part {
        from_ms += PART_MS;
        // The next one starts early, so that it is there when this one ends
        part = mix.begin(from_ms)?;
        // Chunk after chunk
        while now.bytes > 0 {
            output.write(&now.next())?;
            written += 1;
            // Enough to begin with
            if written == AHEAD {
                begin(&mut *output, shared)?;
            }
            // Paused, moved or closed
            if shared.stage() == Stage::Over {
                return Ok(());
            }
        }
    }
    // Shorter than the start needs
    if written < AHEAD {
        begin(&mut *output, shared)?;
    }
    shared.wait_while(Stage::Running, false);
    Ok(())
}

/// Tells the picture that the sound is ready and starts when the picture does.
fn begin(output: &mut dyn sx_platform::sound::SoundOutput, shared: &Shared) -> Result<(), PlatformError> {
    shared.set(Stage::Ready);
    // The picture may have gone on without it
    if shared.wait_while(Stage::Ready, false) == Stage::Running {
        output.start()
    } else {
        Ok(())
    }
}
