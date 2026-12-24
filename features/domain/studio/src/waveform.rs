//! The loudness of a sound file over time, for the timeline.
//!
//! Original: none (deviation X19, plan v8 U-17).

use std::collections::{HashMap, HashSet};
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
pub struct Waveforms {
    known: Mutex<HashMap<(String, usize), Peaks>>,
    /// The files somebody reads or has read.
    claimed: Mutex<HashSet<String>>,
}

/// The loudness of the first `length_ms` of a sound in `count` equal parts, the loudest value of each. Behind the end of the sound it is
/// silent.
pub fn bars(peaks: &[f32], length_ms: f64, count: usize) -> Vec<f32> {
    let each = length_ms / 1000.0 * f64::from(PEAKS_PER_SECOND) / count.max(1) as f64;
    (0..count)
        .map(|bar| {
            let from = (bar as f64 * each) as usize;
            // At least one value, also where a bar is shorter than that
            let to = (((bar + 1) as f64 * each) as usize)
                .max(from + 1)
                .min(peaks.len());
            let part = peaks.get(from..to).unwrap_or_default();
            part.iter().copied().fold(0.0, f32::max)
        })
        .collect()
}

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
    /// Whether nobody reads `file` yet; the caller does it now.
    pub fn claim(&self, file: &str) -> bool {
        let mut claimed = self.claimed.lock().unwrap_or_else(PoisonError::into_inner);
        claimed.insert(file.to_owned())
    }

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
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        known.insert((file.to_owned(), track), Arc::clone(&peaks));
        Ok(peaks)
    }

    /// The peaks when they were read already.
    pub fn known(&self, file: &str, track: usize) -> Option<Peaks> {
        let known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        known.get(&(file.to_owned(), track)).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A second of silence and a second of sound in four bars; behind the end of the file it is silent. Covers: [F-RL-TL-07]
    #[test]
    fn the_bars_show_where_the_sound_is() {
        let mut peaks = vec![0.0; 100];
        peaks.extend(vec![0.5; 100]);
        peaks[199] = 0.75;
        assert_eq!(bars(&peaks, 2000.0, 4), [0.0, 0.0, 0.5, 0.75]);
        assert_eq!(bars(&peaks, 4000.0, 4), [0.0, 0.75, 0.0, 0.0]);
        // More bars than values, and none
        assert_eq!(bars(&[0.25], 10.0, 3), [0.25, 0.25, 0.25]);
        assert!(bars(&peaks, 2000.0, 0).is_empty());
    }
}
