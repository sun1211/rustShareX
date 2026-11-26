//! The scheduler: keyed timers on a clock that tests can fake (architect §7, origin `Timer`).
//!
//! Original: none (new architecture). Ported from: `$TS` timer helpers.

use crate::command::CommandRequest;
use crate::dispatcher::{Committed, PostCommit};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Monotonic time since an arbitrary start.
pub trait Clock: Send + Sync {
    /// Time elapsed since the clock started.
    fn now(&self) -> Duration;
}

/// The real clock.
pub struct SystemClock {
    start: Instant,
}

impl SystemClock {
    /// A clock that starts now.
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
        }
    }
}

impl Default for SystemClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for SystemClock {
    fn now(&self) -> Duration {
        self.start.elapsed()
    }
}

/// A clock that only moves when told to.
#[derive(Clone, Default)]
pub struct FakeClock {
    millis: Arc<AtomicU64>,
}

impl FakeClock {
    /// A clock at zero.
    pub fn new() -> Self {
        Self::default()
    }

    /// Moves time forward.
    pub fn advance(&self, by: Duration) {
        let step = u64::try_from(by.as_millis()).unwrap_or(u64::MAX);
        self.millis.fetch_add(step, Ordering::SeqCst);
    }
}

impl Clock for FakeClock {
    fn now(&self) -> Duration {
        Duration::from_millis(self.millis.load(Ordering::SeqCst))
    }
}

/// Names a timer; scheduling the same key again replaces the earlier timer.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TimerKey(pub String);

/// A timer change requested by a command, applied after commit.
#[derive(Clone, Debug, PartialEq)]
pub enum TimerOp {
    /// Run `then` after `after`.
    Schedule {
        /// Timer name.
        key: TimerKey,
        /// Delay from now.
        after: Duration,
        /// The command to run when it fires.
        then: CommandRequest,
    },
    /// Drop the timer.
    Cancel(TimerKey),
}

struct Timer {
    deadline: Duration,
    seq: u64,
    then: CommandRequest,
}

#[derive(Default)]
struct Inner {
    seq: u64,
    timers: HashMap<TimerKey, Timer>,
}

/// All pending timers. Clones share the same set.
#[derive(Clone)]
pub struct Scheduler {
    inner: Arc<Mutex<Inner>>,
    clock: Arc<dyn Clock>,
}

impl Scheduler {
    /// A scheduler on `clock`.
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self {
            inner: Arc::default(),
            clock,
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        // A poisoned lock only means another thread panicked mid-update; the map is still usable.
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Schedules `then` after `after`, replacing a timer with the same key.
    pub fn schedule(&self, key: TimerKey, after: Duration, then: CommandRequest) {
        // The deadline is measured on the injected clock.
        let deadline = self.clock.now() + after;
        let mut inner = self.lock();
        inner.seq += 1;
        let seq = inner.seq;
        inner.timers.insert(key, Timer { deadline, seq, then });
    }

    /// Removes a timer; true when it existed.
    pub fn cancel(&self, key: &TimerKey) -> bool {
        self.lock().timers.remove(key).is_some()
    }

    /// Number of pending timers.
    pub fn pending(&self) -> usize {
        self.lock().timers.len()
    }

    /// Earliest deadline, so the shell knows how long it may sleep.
    pub fn next_deadline(&self) -> Option<Duration> {
        self.lock().timers.values().map(|t| t.deadline).min()
    }

    /// Removes and returns every timer that is due, earliest first (ties in scheduling order).
    pub fn poll_due(&self) -> Vec<(TimerKey, CommandRequest)> {
        let now = self.clock.now();
        let mut inner = self.lock();
        // Collect the due keys first so the map is not mutated while it is iterated.
        let mut due: Vec<(Duration, u64, TimerKey)> = inner
            .timers
            .iter()
            .filter(|(_, t)| t.deadline <= now)
            .map(|(k, t)| (t.deadline, t.seq, k.clone()))
            .collect();
        due.sort();
        due.into_iter()
            .filter_map(|(_, _, key)| inner.timers.remove(&key).map(|t| (key, t.then)))
            .collect()
    }

    /// Applies one requested change.
    pub fn apply(&self, op: TimerOp) {
        // Schedule and cancel share one entry point so the hook stays a loop.
        match op {
            TimerOp::Schedule { key, after, then } => self.schedule(key, after, then),
            TimerOp::Cancel(key) => {
                self.cancel(&key);
            }
        }
    }
}

/// Post-commit step 12: applies the timer changes the command asked for, in order.
pub struct TimerHook(pub Scheduler);

impl PostCommit for TimerHook {
    fn after_commit(&mut self, committed: &mut Committed<'_>) {
        // Schedule and cancel arrive as one ordered list, so "cancel then schedule" keeps its meaning.
        for op in committed.outbox.take::<TimerOp>() {
            self.0.apply(op);
        }
    }
}
