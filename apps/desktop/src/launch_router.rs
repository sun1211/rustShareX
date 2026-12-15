//! The queue of forwarded command lines: a line waits until the app is ready and a settings reload is over, and one that waited
//! longer than five seconds for readiness is dropped.
//!
//! Original: `SingleInstanceCommandRouter` (waits for `MarkReady` for at most five seconds). Ported from: `$TS`
//! `packages/core/src/services/app-service.ts` `createCommandRouter`.

use std::time::{Duration, Instant};

/// How long a line may wait for readiness before it is dropped (`COMMAND_READY_TIMEOUT_MS`).
pub const READY_TIMEOUT: Duration = Duration::from_secs(5);

/// One forwarded line and when it arrived.
struct Waiting {
    args: Vec<String>,
    arrived: Instant,
    // The router was ready and not paused when the line arrived: it needs no wait and has no drop timer
    immediate: bool,
}

/// What `take` decided.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Taken {
    /// The lines that run now, oldest first.
    pub run: Vec<Vec<String>>,
    /// How many lines were dropped for waiting longer than [`READY_TIMEOUT`].
    pub dropped: usize,
}

/// Holds forwarded lines until they may run.
#[derive(Default)]
pub struct LaunchRouter {
    ready: bool,
    paused: bool,
    waiting: Vec<Waiting>,
}

impl LaunchRouter {
    /// The app finished starting: waiting lines may run.
    pub fn mark_ready(&mut self) {
        self.ready = true;
    }

    /// A settings reload starts: lines wait until [`Self::resume`].
    pub fn pause(&mut self) {
        self.paused = true;
    }

    /// The settings reload ended.
    pub fn resume(&mut self) {
        self.paused = false;
    }

    /// A second instance forwarded this line.
    pub fn receive(&mut self, args: Vec<String>, now: Instant) {
        // A line that arrives while the router can run it needs no wait
        let immediate = self.ready && !self.paused;
        self.waiting.push(Waiting {
            args,
            arrived: now,
            immediate,
        });
    }

    /// The lines that may run at `now`, oldest first, and how many were dropped.
    pub fn take(&mut self, now: Instant) -> Taken {
        let mut taken = Taken::default();
        let able = self.ready && !self.paused;
        let mut kept = Vec::new();
        // One pass in arrival order: a line runs, waits, or is dropped
        for line in self.waiting.drain(..) {
            // A line that had to wait and waited out the limit is dropped, and readiness later does not bring it back
            if !line.immediate && now.duration_since(line.arrived) >= READY_TIMEOUT {
                taken.dropped += 1;
            } else if able || line.immediate {
                taken.run.push(line.args);
            } else {
                kept.push(line);
            }
        }
        self.waiting = kept;
        taken
    }
}
