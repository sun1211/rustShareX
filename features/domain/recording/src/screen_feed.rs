//! The screen from the OS itself on its way to FFmpeg (RL-REC-16): a thread hands every picture on with its time.
//!
//! Original: none (deviation X19, plan v8 U-46).

use std::io::Write;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use sx_contracts::cancel::{CancelSource, CancelToken};
use sx_ffmpeg::raw_stream::{picture_header, stream_header};
use sx_ffmpeg::studio::ScreenInput;
use sx_geometry::{Physical, Rect};
use sx_platform::capture::{ScreenStream, ScreenStreamRequest, ScreenStreamer, StreamPicture};
use sx_platform::error::{PlatformError, PlatformResult};
use sx_platform::process::{Feed, ProcessRunner};
use sx_platform::time::Clock;

/// Pictures per second of a Studio recording (`$RL` `ScreenCaptureKitRecorder.swift:416`).
pub(crate) const STUDIO_FPS: u32 = 60;
/// How long the OS gets for its first picture.
const FIRST_PICTURE: Duration = Duration::from_secs(5);
/// How long FFmpeg gets to open the feed.
const CONNECT: Duration = Duration::from_secs(15);
/// A screen that does not change is told again after this time: FFmpeg counts its time by the pictures, and so do the sounds beside them.
const STILL: Duration = Duration::from_millis(100);

/// A running feed; dropping it ends the stream.
pub(crate) struct ScreenFeed {
    input: ScreenInput,
    ended: Arc<AtomicBool>,
}

/// What the thread of a feed works with.
struct Pump {
    stream: Box<dyn ScreenStream>,
    /// The picture shown last.
    last: StreamPicture,
    time: Arc<dyn Clock>,
    ended: Arc<AtomicBool>,
}

impl ScreenFeed {
    /// Starts the stream of `area` and waits for its first picture. When the OS ends the stream later, `stop` finishes the recording.
    ///
    /// # Errors
    /// Why the screen cannot come from the OS; FFmpeg's own device is the way then.
    pub fn open(
        streamer: &dyn ScreenStreamer,
        runner: &dyn ProcessRunner,
        (area, hidden): (Rect<Physical>, &[String]),
        (time, stop): (Arc<dyn Clock>, CancelToken),
    ) -> PlatformResult<Self> {
        let request = ScreenStreamRequest {
            area,
            fps: STUDIO_FPS,
            hidden: hidden.to_vec(),
        };
        let mut stream = streamer.start(&request)?;
        let last = stream.next(FIRST_PICTURE)?.ok_or(PlatformError::TimedOut)?;
        // FFmpeg gets an address, so its standard input stays free for the `q` that ends it
        let feed = runner.open_feed()?;
        let input = ScreenInput {
            address: feed.address().to_owned(),
            size: stream.size(),
        };
        let ended = Arc::new(AtomicBool::new(false));
        let mut pump = Pump {
            stream,
            last,
            time,
            ended: Arc::clone(&ended),
        };
        let run = move || {
            // FFmpeg went away, or the OS ended the stream: then the recording ends with what it has
            if pump.run(feed).is_err() && !pump.ended.load(Ordering::SeqCst) {
                tracing::warn!("the screen stream ended early");
                stop.cancel();
            }
        };
        std::thread::Builder::new()
            .name("screen-feed".into())
            .spawn(run)
            .map_err(|error| PlatformError::Io(error.to_string()))?;
        Ok(Self { input, ended })
    }

    /// What FFmpeg reads.
    pub fn input(&self) -> &ScreenInput {
        &self.input
    }
}

impl Drop for ScreenFeed {
    fn drop(&mut self) {
        self.ended.store(true, Ordering::SeqCst);
    }
}

impl Pump {
    /// Hands the pictures on until the feed is dropped.
    fn run(&mut self, feed: Box<dyn Feed>) -> PlatformResult<()> {
        let mut writer = feed.accept(CONNECT)?;
        // The newest one that came while FFmpeg started
        while let Some(newer) = self.stream.next(Duration::ZERO)? {
            self.last = newer;
        }
        let failed = |error: std::io::Error| PlatformError::Io(error.to_string());
        writer
            .write_all(&stream_header(self.stream.size()))
            .map_err(failed)?;
        // Nothing has changed since, so the picture is as good as new
        self.last.time_ms = self.still_time();
        // One picture after the other
        while !self.ended.load(Ordering::SeqCst) {
            let header = picture_header(self.last.time_ms.round() as u64, self.last.nv12.len());
            writer.write_all(&header).map_err(failed)?;
            writer.write_all(&self.last.nv12).map_err(failed)?;
            // The next one, or the same again
            match self.stream.next(STILL)? {
                Some(newer) => {
                    self.last = StreamPicture {
                        // Never back in time, also when the still one was told just before
                        time_ms: newer.time_ms.max(self.last.time_ms + 1.0),
                        ..newer
                    };
                }
                None => self.last.time_ms = self.still_time(),
            }
        }
        Ok(())
    }

    /// The time of a picture that is still on the screen: a picture ago, so that a change that is under way comes after it.
    fn still_time(&self) -> f64 {
        let now = self.time.uptime_ms().unwrap_or(self.last.time_ms);
        (now - 1000.0 / f64::from(STUDIO_FPS)).max(self.last.time_ms + 1.0)
    }
}
