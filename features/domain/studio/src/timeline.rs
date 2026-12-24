//! The pictures of the timeline in order: for every frame of the output the frame of the recording its clip shows.
//!
//! Original: none (deviation X19, plan v8 K-09).

use crate::decode::{DecodeError, Frame, FrameSource, FrameStream};
use sx_studio_model::{
    Clip, Moment, SpeedRegion, clip_at, output_duration, output_to_timeline, timeline_duration,
    timeline_to_output, timeline_to_source,
};

/// A gap up to this many seconds is decoded and dropped, which is faster than a new FFmpeg.
const SKIP_SECONDS: f64 = 2.0;
/// Takes a time that is a frame boundary up to rounding to the later frame.
const ROUNDING: f64 = 1e-6;

/// Reads the frames of a file one after the other and starts again only for a jump.
pub struct FrameReader<'a> {
    source: &'a FrameSource,
    size: (u32, u32),
    stream: Option<FrameStream>,
    current: Option<Frame>,
}

impl<'a> FrameReader<'a> {
    /// Frames of `size` pixels.
    pub fn new(source: &'a FrameSource, size: (u32, u32)) -> Self {
        Self {
            source,
            size,
            stream: None,
            current: None,
        }
    }

    /// The frame at `ms` of the file.
    ///
    /// # Errors
    /// [`DecodeError`].
    pub fn at(&mut self, ms: f64) -> Result<Option<&Frame>, DecodeError> {
        self.seek((ms * self.source.fps() / 1000.0 + ROUNDING).floor() as u64)
    }

    /// Makes frame `wanted` the current one. After the last picture of the recording that one stays.
    ///
    /// # Errors
    /// [`DecodeError`].
    pub fn seek(&mut self, wanted: u64) -> Result<Option<&Frame>, DecodeError> {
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
        Ok(self.current.as_ref())
    }
}

/// The frames of a timeline at a steady rate.
pub struct TimelineFrames<'a> {
    source: &'a FrameSource,
    clips: &'a [Clip],
    speeds: &'a [SpeedRegion],
    fps: f64,
    reader: FrameReader<'a>,
    next: u64,
    total: u64,
}

/// The moment of the recording shown at timeline time `time`, not rounded to milliseconds.
pub fn source_time(time: f64, clips: &[Clip]) -> f64 {
    // Inside a clip: source = source start + time in the clip x speed. Without clips the timeline is the recording
    let source = match clip_at(time as i64, clips) {
        Some(clip) => clip.source_start() as f64 + (time - clip.start_ms as f64) * clip.safe_speed(),
        None if clips.is_empty() => time,
        None => timeline_to_source(time as i64, clips) as f64,
    };
    source.max(0.0)
}

impl<'a> TimelineFrames<'a> {
    /// Frames of `size` pixels, `fps` a second, from the start of the timeline of clips and speed regions.
    pub fn new(
        source: &'a FrameSource,
        (clips, speeds): (&'a [Clip], &'a [SpeedRegion]),
        fps: f64,
        size: (u32, u32),
    ) -> Self {
        let mut frames = Self {
            source,
            clips,
            speeds,
            fps,
            reader: FrameReader::new(source, size),
            next: 0,
            total: 0,
        };
        frames.total = (frames.output_ms() * frames.fps / 1000.0).round() as u64;
        frames
    }

    /// Goes on with the frame shown at timeline time `ms`.
    pub fn start_at(&mut self, ms: u64) {
        let output = timeline_to_output(ms as f64, self.speeds, self.duration_ms());
        self.next = (output * self.fps / 1000.0 + ROUNDING).floor() as u64;
    }

    /// Length of the timeline.
    pub fn duration_ms(&self) -> i64 {
        timeline_duration(
            self.clips,
            i64::try_from(self.source.duration_ms()).unwrap_or(i64::MAX),
        )
    }

    /// Length of the finished video.
    pub fn output_ms(&self) -> f64 {
        output_duration(self.speeds, self.duration_ms())
    }

    /// How many frames there are.
    pub fn total(&self) -> u64 {
        self.total
    }

    /// The next frame and its moment; `None` after the last one.
    ///
    /// # Errors
    /// [`DecodeError`].
    pub fn advance(&mut self) -> Result<Option<(Moment, &Frame)>, DecodeError> {
        // All frames were given out
        if self.next >= self.total {
            return Ok(None);
        }
        let output_ms = self.next as f64 * 1000.0 / self.fps;
        self.next += 1;
        let timeline_ms = output_to_timeline(output_ms, self.speeds, self.duration_ms());
        let source_ms = source_time(timeline_ms, self.clips);
        let moment = Moment {
            output_ms,
            timeline_ms,
            source_ms,
        };
        Ok(self.reader.at(source_ms)?.map(|frame| (moment, frame)))
    }
}
