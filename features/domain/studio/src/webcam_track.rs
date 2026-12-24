//! The webcam recording beside the screen recording: which of its pictures belongs to a moment.
//!
//! Original: none (deviation X19, plan v8 U-28).

use crate::decode::{Frame, FrameSource};
use crate::timeline::FrameReader;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use sx_platform::process::ProcessRunner;
use sx_studio_model::{FrameLook, Wallpaper, Webcam};

/// The time in a webcam recording of `length` milliseconds that belongs to `source_ms` of the screen recording. `None` before the
/// webcam started. After its end it starts again when it repeats, and otherwise its last picture stays.
pub fn webcam_time(webcam: &Webcam, source_ms: f64, length: f64) -> Option<f64> {
    let time = source_ms - webcam.time_offset_ms as f64;
    // Not started yet, or an empty file
    if time < 0.0 || length <= 0.0 {
        return None;
    }
    // Again from the start, or its last picture
    Some(if webcam.repeat {
        time % length
    } else {
        time.min(length)
    })
}

/// The video behind the recording: played like a webcam that starts at once and repeats. A background that is no video is switched off.
pub fn get_backdrop(look: &FrameLook) -> Webcam {
    // Only a video has pictures of its own
    let source_path = match Wallpaper::read(&look.wallpaper) {
        Some(Wallpaper::Video(path)) => Some(path),
        _ => None,
    };
    Webcam {
        enabled: source_path.is_some(),
        source_path,
        repeat: true,
        ..Webcam::default()
    }
}

/// The webcam file of the open project; opened when it is needed and again only for another path.
#[derive(Default)]
pub struct WebcamFile {
    /// The path, and the file unless it cannot be read.
    known: Mutex<Option<(String, Option<Arc<FrameSource>>)>>,
}

impl WebcamFile {
    /// The file of `webcam`, or `None` when there is none, it is switched off or cannot be read.
    pub fn open(
        &self,
        runner: &Arc<dyn ProcessRunner>,
        ffmpeg: &str,
        webcam: &Webcam,
    ) -> Option<Arc<FrameSource>> {
        let path = webcam.source_path.as_ref().filter(|_| webcam.enabled)?;
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        // Opened before
        if let Some((_, source)) = known.as_ref().filter(|(known, _)| known == path) {
            return source.clone();
        }
        // A video without its webcam is better than none
        let source = FrameSource::open(Arc::clone(runner), ffmpeg, Path::new(path)).ok();
        let source = source.map(Arc::new);
        *known = Some((path.clone(), source.clone()));
        source
    }

    /// Width and height of the file that was opened last.
    pub fn size(&self) -> Option<(u32, u32)> {
        let known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        let (_, source) = known.as_ref()?;
        source.as_ref().map(|source| source.size())
    }
}

/// The pictures of a webcam recording in the order of the video.
pub struct WebcamFrames<'a> {
    webcam: &'a Webcam,
    length: f64,
    reader: FrameReader<'a>,
}

impl<'a> WebcamFrames<'a> {
    /// The pictures of `source` in `size`.
    pub fn new(webcam: &'a Webcam, source: &'a FrameSource, size: (u32, u32)) -> Self {
        Self {
            webcam,
            length: source.duration_ms() as f64,
            reader: FrameReader::new(source, size),
        }
    }

    /// The picture that belongs to `source_ms` of the screen recording; `None` when there is none or it cannot be read.
    pub fn at(&mut self, source_ms: f64) -> Option<&Frame> {
        let time = webcam_time(self.webcam, source_ms, self.length)?;
        self.reader.at(time).ok().flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// U-U28-3: a webcam that started 500 ms later shows its picture of 500 ms before; the end repeats or stays.
    /// Covers: [F-RL-LK-11]
    #[test]
    fn the_offset_moves_the_webcam() {
        let webcam = |time_offset_ms, repeat| Webcam {
            time_offset_ms,
            repeat,
            ..Webcam::default()
        };
        let late = webcam(500, false);
        assert_eq!(webcam_time(&late, 2000.0, 5000.0), Some(1500.0));
        assert_eq!(webcam_time(&late, 499.0, 5000.0), None);
        assert_eq!(webcam_time(&webcam(-200, false), 0.0, 5000.0), Some(200.0));
        // Behind the end
        assert_eq!(webcam_time(&late, 6500.0, 5000.0), Some(5000.0));
        assert_eq!(webcam_time(&webcam(500, true), 6500.0, 5000.0), Some(1000.0));
    }
}
