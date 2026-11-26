//! Upload progress with a smoothed speed: the average of the last ten 250 ms speed samples.
//!
//! Original: `ProgressManager.cs`. Ported from: `$TS uploaders/progress.ts`. The clock is an input (milliseconds from any
//! fixed origin), so the tracker is deterministic.

/// Original: `smoothTime`.
pub const PROGRESS_SMOOTH_MS: u64 = 250;

/// How many speed samples are averaged.
const SPEED_SAMPLES: usize = 10;

/// A progress report.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProgressInfo {
    /// Bytes sent.
    pub position: u64,
    /// Bytes to send.
    pub length: u64,
    /// Percent, 0 to 100.
    pub percentage: f64,
    /// Bytes per second, averaged over the last ten samples.
    pub speed: f64,
    /// Time since the start (up to the end of the data).
    pub elapsed_ms: u64,
    /// Estimated time left; 0 while the speed is unknown.
    pub remaining_ms: f64,
}

/// The tracker of one body being sent.
#[derive(Clone, Debug)]
pub struct UploadProgress {
    length: u64,
    position: u64,
    speed_bytes: u64,
    speed: f64,
    started: u64,
    sample_start: u64,
    stopped: Option<u64>,
    samples: Vec<f64>,
}

impl UploadProgress {
    /// Starts tracking `length` bytes at `start_position`; `now_ms` is the clock reading.
    pub fn new(length: u64, start_position: u64, now_ms: u64) -> Self {
        Self {
            length,
            position: start_position,
            speed_bytes: 0,
            speed: 0.0,
            started: now_ms,
            sample_start: now_ms,
            stopped: None,
            samples: Vec::new(),
        }
    }

    /// Adds the bytes just sent; true when the report should be shown (the end, or a new speed sample).
    pub fn update(&mut self, bytes: u64, now_ms: u64) -> bool {
        self.position = self.position.saturating_add(bytes);
        self.speed_bytes = self.speed_bytes.saturating_add(bytes);
        // The end of the data always reports
        if self.position >= self.length {
            self.position = self.length;
            self.stopped = Some(now_ms);
            // Report the end
            return true;
        }
        let elapsed = now_ms.saturating_sub(self.sample_start);
        // A new speed sample every 250 ms
        if elapsed > PROGRESS_SMOOTH_MS {
            self.samples
                .push(self.speed_bytes as f64 / (elapsed as f64 / 1000.0));
            // Only the last ten samples count
            if self.samples.len() > SPEED_SAMPLES {
                self.samples.remove(0);
            }
            self.speed = self.samples.iter().sum::<f64>() / self.samples.len() as f64;
            self.speed_bytes = 0;
            self.sample_start = now_ms;
            // Report the new sample
            return true;
        }
        false
    }

    /// The current report; `now_ms` is the clock reading (ignored once the data has ended).
    pub fn info(&self, now_ms: u64) -> ProgressInfo {
        // An empty body is complete
        let percentage = if self.length == 0 {
            100.0
        } else {
            self.position as f64 / self.length as f64 * 100.0
        };
        // Time left follows the speed; unknown speed gives 0
        let remaining_ms = if self.speed > 0.0 {
            self.length.saturating_sub(self.position) as f64 / self.speed * 1000.0
        } else {
            0.0
        };
        ProgressInfo {
            position: self.position,
            length: self.length,
            percentage,
            speed: self.speed,
            elapsed_ms: self.stopped.unwrap_or(now_ms).saturating_sub(self.started),
            remaining_ms,
        }
    }
}
