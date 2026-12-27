//! Pictures of a recording: the frame at a time, or all frames from a time on, decoded by an FFmpeg process that writes
//! raw RGBA to a pipe (ADR 0025 D5). The calls block; the user interface makes them on a worker thread.

use std::collections::VecDeque;
use std::io::Read;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use sx_ffmpeg::parse::{audio_track_names, parse_media_info};
use sx_ffmpeg::{DecodeRange, build_decode_args};
use sx_platform::error::PlatformError;
use sx_platform::process::{ProcessControl, ProcessRunner, SpawnRequest};

/// Bytes of pictures kept for seeking back and forth, per video: 32 of a 960x540 preview. A limit by number let a cropped 4K
/// recording hold 2 GiB.
const CACHE_BYTES: usize = 64 * 1024 * 1024;
/// How far before the end of the file the search for the last picture starts; each further try goes four times as far.
const TAIL_SECONDS: f64 = 1.0;

/// Why there is no picture.
#[derive(Debug, thiserror::Error)]
pub enum DecodeError {
    /// A newer seek or play replaced this one.
    #[error("the decoding was replaced by a newer one")]
    Cancelled,
    /// The file has no picture track FFmpeg can read.
    #[error("the file is not a readable video")]
    NotAVideo,
    /// FFmpeg ended with an error.
    #[error("FFmpeg failed with code {0:?}")]
    Failed(Option<i32>),
    /// FFmpeg could not be started.
    #[error(transparent)]
    Platform(#[from] PlatformError),
}

/// One picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    /// Number of the frame in the video, counted from 0.
    pub number: u64,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Rows from the top, 4 bytes a pixel.
    pub rgba: Vec<u8>,
}

/// The decoding that runs now. There is at most one per source.
#[derive(Default)]
struct Current {
    /// Counts the decodings; a stream with an older number was replaced.
    turn: u64,
    /// Gone once the stream that owns the process was dropped.
    process: Option<Weak<dyn ProcessControl>>,
}

/// The pictures kept for seeking back and forth. The one used last is at the back.
#[derive(Default)]
struct FrameCache {
    frames: VecDeque<Arc<Frame>>,
    /// Bytes of all pictures in `frames`.
    bytes: usize,
}

impl FrameCache {
    /// The picture of frame `number` in `size`; it becomes the one used last.
    fn get(&mut self, number: u64, size: (u32, u32)) -> Option<Arc<Frame>> {
        // The same frame at another size is another picture
        let at = self
            .frames
            .iter()
            .position(|frame| frame.number == number && (frame.width, frame.height) == size)?;
        let frame = self.frames.remove(at)?;
        self.frames.push_back(Arc::clone(&frame));
        Some(frame)
    }

    /// Adds a picture; the ones not used for the longest time leave a full cache.
    fn keep(&mut self, frame: Frame) -> Arc<Frame> {
        let frame = Arc::new(frame);
        self.bytes += frame.rgba.len();
        self.frames.push_back(Arc::clone(&frame));
        // The new picture stays, also when it alone is over the limit
        while self.bytes > CACHE_BYTES && self.frames.len() > 1 {
            // Never empty here: more than one is left
            let Some(oldest) = self.frames.pop_front() else {
                break;
            };
            self.bytes -= oldest.rgba.len();
        }
        frame
    }
}

/// The decoder of one video file.
pub struct FrameSource {
    runner: Arc<dyn ProcessRunner>,
    ffmpeg: String,
    input: String,
    fps: f64,
    size: (u32, u32),
    duration_ms: u64,
    sounds: Vec<String>,
    starts_early: bool,
    current: Arc<Mutex<Current>>,
    /// At most [`CACHE_BYTES`].
    cache: Mutex<FrameCache>,
}

/// The lock, also after a panic elsewhere: the data behind these locks is valid after every statement.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl FrameSource {
    /// Reads the size, rate and length of `video`.
    ///
    /// # Errors
    /// [`DecodeError::NotAVideo`] or [`DecodeError::Platform`].
    pub fn open(runner: Arc<dyn ProcessRunner>, ffmpeg: &str, video: &Path) -> Result<Self, DecodeError> {
        let input = video.to_string_lossy().into_owned();
        // Without an output FFmpeg prints what it knows about the input and ends with an error code
        let request = SpawnRequest {
            program: ffmpeg.to_owned(),
            args: ["-hide_banner", "-nostdin", "-i", &input]
                .map(str::to_owned)
                .to_vec(),
            ..SpawnRequest::default()
        };
        let output = runner.spawn(request)?.wait()?;
        let said = String::from_utf8_lossy(&output.stderr);
        let info = parse_media_info(&said).ok_or(DecodeError::NotAVideo)?;
        // A rate of zero would make every time frame 0
        let (Some(width), Some(height), Some(fps)) =
            (info.width, info.height, info.fps.filter(|fps| *fps > 0.0))
        else {
            // Sound only, or a track FFmpeg cannot describe
            return Err(DecodeError::NotAVideo);
        };
        Ok(Self {
            runner,
            ffmpeg: ffmpeg.to_owned(),
            input,
            fps,
            size: (width, height),
            duration_ms: info.duration_ms,
            sounds: audio_track_names(&said),
            // `Duration: 00:00:10.02, start: -0.021000, bitrate: ...`
            starts_early: said
                .lines()
                .any(|line| line.trim_start().starts_with("Duration: ") && line.contains(", start: -")),
            current: Arc::default(),
            cache: Mutex::default(),
        })
    }

    /// The file it reads.
    pub fn file(&self) -> &str {
        &self.input
    }

    /// Width and height of the video.
    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    /// Frames per second of the video.
    pub fn fps(&self) -> f64 {
        self.fps
    }

    /// Length of the file.
    pub fn duration_ms(&self) -> u64 {
        self.duration_ms
    }

    /// The names of the sound tracks of the file: `system`, `mic`, or `mixed` for a file from elsewhere.
    pub fn sounds(&self) -> &[String] {
        &self.sounds
    }

    /// The frame shown at `time_ms`: frame floor(time x fps), or the last one when the time is past the end.
    ///
    /// # Errors
    /// [`DecodeError`].
    pub fn frame_at(&self, time_ms: u64, size: (u32, u32)) -> Result<Arc<Frame>, DecodeError> {
        let number = self.number_at(time_ms.min(self.duration_ms));
        // Seen before: no process
        if let Some(frame) = lock(&self.cache).get(number, size) {
            return Ok(frame);
        }
        // One picture is enough for a seek
        let frame = match self.start(number, Some(1), size)?.next() {
            Some(frame) => frame?,
            // The sound can be longer than the picture
            None => self.last_frame(size)?,
        };
        Ok(lock(&self.cache).keep(frame))
    }

    /// All frames from `time_ms` to the end, as fast as they are taken. It replaces the decoding that runs.
    ///
    /// # Errors
    /// [`DecodeError::Platform`] when FFmpeg cannot be started.
    pub fn play_from(&self, time_ms: u64, size: (u32, u32)) -> Result<FrameStream, DecodeError> {
        self.start(self.number_at(time_ms), None, size)
    }

    /// The number of the frame shown at `time_ms`.
    fn number_at(&self, time_ms: u64) -> u64 {
        (time_ms as f64 / 1000.0 * self.fps).floor() as u64
    }

    /// The last picture of the file: decode a piece before the end, a longer one while it holds none.
    fn last_frame(&self, size: (u32, u32)) -> Result<Frame, DecodeError> {
        let end = self.number_at(self.duration_ms);
        let mut back = TAIL_SECONDS;
        // Ends at the start of the file at the latest
        loop {
            let first = end.saturating_sub((back * self.fps).ceil() as u64);
            // An error comes last too, so it is not lost here
            if let Some(frame) = self.start(first, None, size)?.last() {
                return frame;
            }
            // The whole file was read
            if first == 0 {
                return Err(DecodeError::NotAVideo);
            }
            back *= 4.0;
        }
    }

    /// Ends the running decoding and starts a new one.
    fn start(&self, first: u64, frames: Option<u32>, size: (u32, u32)) -> Result<FrameStream, DecodeError> {
        let range = DecodeRange {
            first_frame: first,
            frames,
            fps: self.fps,
            size,
            starts_early: self.starts_early,
        };
        let request = SpawnRequest {
            program: self.ffmpeg.clone(),
            args: build_decode_args(&self.input, &range),
            ..SpawnRequest::default()
        };
        // Held until the new process is known, so that two callers cannot leave two processes behind
        let mut current = lock(&self.current);
        current.turn += 1;
        // The old stream sees the new turn and reports that it was replaced
        if let Some(old) = current.process.take().and_then(|process| process.upgrade()) {
            old.kill_tree()?;
        }
        let process = self.runner.spawn_piped(request)?;
        let control: Arc<dyn ProcessControl> = Arc::from(process.control);
        current.process = Some(Arc::downgrade(&control));
        Ok(FrameStream {
            stdout: process.stdout,
            control,
            current: Arc::clone(&self.current),
            turn: current.turn,
            next: first,
            size,
            ended: false,
        })
    }
}

/// Frames in order, read from a running FFmpeg. The process waits while nobody takes frames and ends with the stream.
pub struct FrameStream {
    stdout: Box<dyn Read + Send>,
    control: Arc<dyn ProcessControl>,
    current: Arc<Mutex<Current>>,
    turn: u64,
    next: u64,
    size: (u32, u32),
    ended: bool,
}

impl FrameStream {
    /// Why the pipe gave no further picture: `None` is the end of the video.
    fn end(&mut self) -> Option<DecodeError> {
        self.ended = true;
        // The kill of a newer decoding looks like a failure of FFmpeg, so it is asked first
        if lock(&self.current).turn != self.turn {
            return Some(DecodeError::Cancelled);
        }
        // The pipe closed by itself: the exit code tells the end from a failure
        match self.control.wait() {
            Ok(output) if output.code == Some(0) => None,
            Ok(output) => Some(DecodeError::Failed(output.code)),
            Err(error) => Some(error.into()),
        }
    }
}

impl Iterator for FrameStream {
    type Item = Result<Frame, DecodeError>;

    fn next(&mut self) -> Option<Self::Item> {
        // One error or the end is reported once
        if self.ended {
            return None;
        }
        let (width, height) = self.size;
        let mut rgba = vec![0; width as usize * height as usize * 4];
        // Also a replaced stream ends here, although its pipe may still hold a picture
        if self.stdout.read_exact(&mut rgba).is_err() || lock(&self.current).turn != self.turn {
            return self.end().map(Err);
        }
        let number = self.next;
        self.next += 1;
        Some(Ok(Frame {
            number,
            width,
            height,
            rgba,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A black picture of frame `number`.
    fn picture(number: u64, width: u32, height: u32) -> Frame {
        Frame {
            number,
            width,
            height,
            rgba: vec![0; width as usize * height as usize * 4],
        }
    }

    /// Covers: (PLAN-001 R4) 67,108,864 bytes hold 32 preview pictures of 2,073,600 bytes.
    #[test]
    fn the_cache_holds_its_byte_limit() {
        let mut cache = FrameCache::default();
        // More than fit
        for number in 0..40 {
            cache.keep(picture(number, 960, 540));
        }
        assert_eq!((cache.frames.len(), cache.bytes), (32, 66_355_200));
    }

    /// Covers: (PLAN-001 R4) pictures of a cropped 4K recording count by their size.
    #[test]
    fn a_large_picture_leaves_room_for_few() {
        let mut cache = FrameCache::default();
        // 33,177,600 bytes each
        for number in 0..5 {
            cache.keep(picture(number, 3840, 2160));
        }
        assert_eq!((cache.frames.len(), cache.bytes), (2, 66_355_200));
    }

    /// Covers: (PLAN-001 R4) one picture above the limit is kept alone, else each look would decode it again.
    #[test]
    fn one_picture_over_the_limit_stays() {
        let mut cache = FrameCache::default();
        cache.keep(picture(0, 960, 540));
        // Twice the limit: everything else leaves
        cache.keep(picture(1, 8192, 4096));
        assert_eq!((cache.frames.len(), cache.bytes), (1, 134_217_728));
        assert_eq!(cache.get(1, (8192, 4096)).map(|frame| frame.number), Some(1));
    }

    /// Covers: (PLAN-001 R4) the picture not used for the longest time leaves first.
    #[test]
    fn the_picture_used_last_stays() {
        let mut cache = FrameCache::default();
        // Exactly full
        for number in 0..32 {
            cache.keep(picture(number, 960, 540));
        }
        assert!(cache.get(0, (960, 540)).is_some());
        cache.keep(picture(32, 960, 540));
        assert!(cache.get(0, (960, 540)).is_some(), "the picture just used left");
        assert!(cache.get(1, (960, 540)).is_none(), "the oldest picture stayed");
    }
}
