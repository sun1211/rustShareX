//! The pictures of the timeline in order: for every frame of the output the frame of the recording its clip shows.
//!
//! Original: none (deviation X19, plan v8 K-09).

use crate::decode::{DecodeError, Frame, FrameSource, FrameStream};
use sx_studio_model::{Clip, clip_at, timeline_duration, timeline_to_source};

/// A gap up to this many seconds is decoded and dropped, which is faster than a new FFmpeg.
const SKIP_SECONDS: f64 = 2.0;
/// Takes a time that is a frame boundary up to rounding to the later frame.
const ROUNDING: f64 = 1e-6;

/// The frames of a timeline at a steady rate.
pub struct TimelineFrames<'a> {
    source: &'a FrameSource,
    clips: &'a [Clip],
    fps: f64,
    size: (u32, u32),
    next: u64,
    total: u64,
    stream: Option<FrameStream>,
    current: Option<Frame>,
}

impl<'a> TimelineFrames<'a> {
    /// Frames of `size` pixels, `fps` a second, from the start of the timeline.
    pub fn new(source: &'a FrameSource, clips: &'a [Clip], fps: u32, size: (u32, u32)) -> Self {
        let mut frames = Self {
            source,
            clips,
            fps: f64::from(fps),
            size,
            next: 0,
            total: 0,
            stream: None,
            current: None,
        };
        frames.total = (frames.duration_ms() as f64 * frames.fps / 1000.0).round() as u64;
        frames
    }

    /// Length of the timeline.
    pub fn duration_ms(&self) -> i64 {
        timeline_duration(
            self.clips,
            i64::try_from(self.source.duration_ms()).unwrap_or(i64::MAX),
        )
    }

    /// How many frames there are.
    pub fn total(&self) -> u64 {
        self.total
    }

    /// The next frame and its time on the timeline; `None` after the last one.
    ///
    /// # Errors
    /// [`DecodeError`].
    pub fn advance(&mut self) -> Result<Option<(f64, &Frame)>, DecodeError> {
        // All frames were given out
        if self.next >= self.total {
            return Ok(None);
        }
        let time = self.next as f64 * 1000.0 / self.fps;
        self.next += 1;
        self.seek(self.number_at(time))?;
        Ok(self.current.as_ref().map(|frame| (time, frame)))
    }

    /// The number of the recording's frame shown at timeline time `time`.
    fn number_at(&self, time: f64) -> u64 {
        // Inside a clip without rounding to milliseconds: source = source start + time in the clip x speed
        let source = match clip_at(time as i64, self.clips) {
            Some(clip) => clip.source_start() as f64 + (time - clip.start_ms as f64) * clip.safe_speed(),
            None if self.clips.is_empty() => time,
            None => timeline_to_source(time as i64, self.clips) as f64,
        };
        (source.max(0.0) * self.source.fps() / 1000.0 + ROUNDING).floor() as u64
    }

    /// Makes frame `wanted` the current one. After the last picture of the recording that one stays.
    fn seek(&mut self, wanted: u64) -> Result<(), DecodeError> {
        let near = (SKIP_SECONDS * self.source.fps()) as u64;
        let reached = self.current.as_ref().map(|frame| frame.number);
        // The first frame, a clip from an earlier moment, or a jump ahead: decode from there
        if reached.is_none_or(|number| wanted < number || wanted > number + near) {
            // The first whole millisecond inside the frame
            let start = (wanted as f64 * 1000.0 / self.source.fps()).ceil() as u64;
            self.stream = Some(self.source.play_from(start, self.size)?);
            self.current = None;
        }
        // Read up to the wanted frame
        while self.current.as_ref().is_none_or(|frame| frame.number < wanted) {
            // No more pictures: the sound can be longer
            let Some(frame) = self.stream.as_mut().and_then(Iterator::next) else {
                break;
            };
            self.current = Some(frame?);
        }
        // Nothing at all from there on: the last picture of the file
        if self.current.is_none() {
            let last = self.source.frame_at(self.source.duration_ms(), self.size)?;
            self.current = Some(Frame {
                number: last.number,
                width: last.width,
                height: last.height,
                rgba: last.rgba.clone(),
            });
        }
        Ok(())
    }
}
