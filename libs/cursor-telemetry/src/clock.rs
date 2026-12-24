//! The recording clock: wall time since the start without the time spent paused.

/// Recording time from the caller's clock. It reads no clock itself: every call passes "now" in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PauseClock {
    /// When the recording started.
    started_at: f64,
    /// Total length of the finished pauses.
    paused_total: f64,
    /// When the running pause began.
    paused_at: Option<f64>,
}

impl PauseClock {
    /// A clock whose recording time is zero at `now_ms`.
    pub fn start(now_ms: f64) -> Self {
        Self {
            started_at: now_ms,
            paused_total: 0.0,
            paused_at: None,
        }
    }

    /// Stops the recording time; a second pause changes nothing.
    pub fn pause(&mut self, now_ms: f64) {
        self.paused_at.get_or_insert(now_ms);
    }

    /// Lets the recording time run again; without a pause it changes nothing.
    pub fn resume(&mut self, now_ms: f64) {
        // Only a running pause adds to the total; a clock that went backwards adds nothing
        if let Some(at) = self.paused_at.take() {
            self.paused_total += (now_ms - at).max(0.0);
        }
    }

    /// Makes `time_ms` the recording time at `now_ms`, for a recording whose real length is known better than this clock.
    pub fn set(&mut self, now_ms: f64, time_ms: f64) {
        // During a pause the time stands still at the moment the pause began
        let until = self.paused_at.unwrap_or(now_ms);
        self.started_at = until - self.paused_total - time_ms;
    }

    /// True between [`Self::pause`] and [`Self::resume`].
    pub fn is_paused(&self) -> bool {
        self.paused_at.is_some()
    }

    /// Recording time at `now_ms`: wall time since the start minus the paused time, never negative.
    pub fn now_ms(&self, now_ms: f64) -> f64 {
        // Inside a pause the time stands still at the moment the pause began
        let until = self.paused_at.unwrap_or(now_ms);
        (until - self.started_at - self.paused_total).max(0.0)
    }
}
