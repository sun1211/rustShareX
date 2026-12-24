//! The loudness of a sound file over time, for the timeline.
//!
//! Original: none (deviation X19, plan v8 U-17).

use std::collections::HashMap;
use std::io::Read;
use std::sync::{Arc, Mutex, PoisonError};
use sx_ffmpeg::{WAVEFORM_RATE, build_waveform_args};
use sx_platform::PlatformError;
use sx_platform::process::{ProcessRunner, SpawnRequest};

/// Peaks per second.
pub const PEAKS_PER_SECOND: u32 = 100;

/// Bytes of one 16-bit value.
const VALUE_BYTES: usize = 2;

/// The peaks of one sound track, each 0 (silence) to 1.
pub type Peaks = Arc<[f32]>;

/// Why there are no peaks.
#[derive(Debug, thiserror::Error)]
pub enum WaveformError {
    /// FFmpeg could not be started or controlled.
    #[error(transparent)]
    Platform(#[from] PlatformError),
    /// The file cannot be read or has no such track.
    #[error("the sound cannot be read")]
    NotASound,
}

/// The peaks that were read, by file and track.
#[derive(Default)]
pub struct Waveforms(Mutex<HashMap<(String, usize), Peaks>>);

/// The loudest value of a stretch of 16-bit values.
fn peak(stretch: &[u8]) -> f32 {
    stretch
        .as_chunks::<VALUE_BYTES>()
        .0
        .iter()
        .map(|bytes| i16::from_le_bytes(*bytes))
        .map(|value| f32::from(value.unsigned_abs()) / f32::from(i16::MIN.unsigned_abs()))
        .fold(0.0, f32::max)
}

impl Waveforms {
    /// The peaks of sound track `track` of `file`, read once. It decodes the whole file, so it is work for a job.
    ///
    /// # Errors
    /// [`WaveformError`].
    pub fn read(
        &self,
        runner: &dyn ProcessRunner,
        ffmpeg: &str,
        file: &str,
        track: usize,
    ) -> Result<Peaks, WaveformError> {
        // Read before
        if let Some(peaks) = self.known(file, track) {
            return Ok(peaks);
        }
        let mut process = runner.spawn_piped(SpawnRequest {
            program: ffmpeg.to_owned(),
            args: build_waveform_args(file, track),
            ..SpawnRequest::default()
        })?;
        let stretch = (WAVEFORM_RATE / PEAKS_PER_SECOND) as usize * VALUE_BYTES;
        let mut peaks = Vec::new();
        // One stretch at a time, because a long file does not fit into memory
        loop {
            let mut bytes = Vec::with_capacity(stretch);
            let taken = process
                .stdout
                .by_ref()
                .take(stretch as u64)
                .read_to_end(&mut bytes);
            // The end, or a pipe that broke; the exit code tells which
            if taken.is_err() || bytes.is_empty() {
                break;
            }
            peaks.push(peak(&bytes));
        }
        // A file without sound ends with an error
        if process.control.wait()?.code != Some(0) || peaks.is_empty() {
            return Err(WaveformError::NotASound);
        }
        let peaks: Peaks = peaks.into();
        let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        known.insert((file.to_owned(), track), Arc::clone(&peaks));
        Ok(peaks)
    }

    /// The peaks when they were read already.
    pub fn known(&self, file: &str, track: usize) -> Option<Peaks> {
        let known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        known.get(&(file.to_owned(), track)).cloned()
    }
}
