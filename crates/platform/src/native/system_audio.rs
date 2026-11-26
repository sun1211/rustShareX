//! System-audio helpers that do not need the OS: the helper's drop report and the back-pressure rule (R8-02).
//!
//! Original: none. Ported from: `$TS packages/node/src/system-audio-source.ts` (`droppedAudioMs`, the high and low
//! water marks of review IR-01). The capture itself (WASAPI loopback, ScreenCaptureKit, a PulseAudio monitor) is the
//! native part of the card and needs its OS; the PCM it yields is s16le stereo 48 kHz (`media::PcmStream`).

/// The most audio held before the helper is told to wait: about 5 s at 192 KB/s. Past it the pipe fills and the
/// helper's `write` blocks, so a slow FFmpeg slows the helper down instead of growing memory.
pub const SYSTEM_AUDIO_HIGH_WATER_BYTES: usize = 1024 * 1024;
/// The queue size under which a paused helper is let go again (about 1.3 s of audio), so resuming does not flap.
pub const SYSTEM_AUDIO_LOW_WATER_BYTES: usize = 256 * 1024;

/// The milliseconds of audio a helper's stderr says it dropped (`dropped-audio-ms=<n>` on a line of its own);
/// `None` when it says nothing about it.
pub fn dropped_audio_ms(stderr: &str) -> Option<u64> {
    // Any line ending (LF, CR or CRLF) ends the report line, like a multi-line `^…$`
    stderr.split(['\n', '\r']).find_map(|line| {
        // The line must be exactly the report: the key, then ASCII digits and nothing else
        let digits = line.strip_prefix("dropped-audio-ms=")?;
        // No digits, or a non-digit anywhere, is not a report
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        // A number beyond u64 is not a believable report either
        digits.parse().ok()
    })
}

/// What the reader of the helper's stdout should do next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    /// Nothing changes.
    Keep,
    /// Stop reading the helper's pipe so it blocks.
    Pause,
    /// Read the helper's pipe again.
    Resume,
}

/// Tracks the audio queued between the helper and the reader and says when to pause and resume the helper.
#[derive(Debug, Default)]
pub struct PcmBackpressure {
    queued: usize,
    paused: bool,
    stopping: bool,
}

impl PcmBackpressure {
    /// An empty queue, helper running.
    pub fn new() -> Self {
        Self::default()
    }

    /// The helper delivered `bytes`: pauses it once the queue is past the high-water mark (never after a stop).
    pub fn on_data(&mut self, bytes: usize) -> Flow {
        self.queued = self.queued.saturating_add(bytes);
        // Only a running helper is paused, and not once the recording is stopping
        if !self.paused && !self.stopping && self.queued > SYSTEM_AUDIO_HIGH_WATER_BYTES {
            self.paused = true;
            return Flow::Pause;
        }
        Flow::Keep
    }

    /// The reader took `bytes`: resumes a paused helper once the queue is below the low-water mark.
    pub fn on_read(&mut self, bytes: usize) -> Flow {
        self.queued = self.queued.saturating_sub(bytes);
        // The gap between the marks keeps this from flapping on every chunk
        if self.paused && self.queued < SYSTEM_AUDIO_LOW_WATER_BYTES {
            self.paused = false;
            return Flow::Resume;
        }
        Flow::Keep
    }

    /// The recording stops: a paused helper runs again so its last write on SIGINT can finish, and nothing pauses
    /// it afterwards.
    pub fn on_stop(&mut self) -> Flow {
        self.stopping = true;
        // Only a paused helper needs resuming
        if self.paused {
            self.paused = false;
            return Flow::Resume;
        }
        Flow::Keep
    }

    /// Bytes queued and not yet read.
    pub fn queued(&self) -> usize {
        self.queued
    }
}
