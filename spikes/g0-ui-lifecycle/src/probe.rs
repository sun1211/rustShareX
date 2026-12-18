//! What a UI host tells the scenario driver: the tray is ready, a window drew its first frame, the UI stack is gone.
//!
//! The driver (its own thread) waits on counters instead of flags, so a late event of an earlier step can never be taken
//! for the event of the next one.

use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// What the hosts have reported so far.
#[derive(Default)]
struct Counters {
    /// Milliseconds from the start of the process to the tray icon being installed.
    tray_ms: Option<f64>,
    /// Milliseconds from the start of the process to the event loop calling `resumed` (the tray is made after this).
    loop_ms: Option<f64>,
    /// First frames drawn after an Up.
    ups: u64,
    /// Downs finished (the UI stack dropped or hidden).
    downs: u64,
}

/// Shared between the host (event-loop thread) and the driver thread.
pub struct Probe {
    /// The moment the process started, taken first thing in `main`.
    start: Instant,
    state: Mutex<Counters>,
    changed: Condvar,
    /// Sentences the hosts add for the report (a failed call, a registered hotkey).
    notes: Mutex<Vec<String>>,
}

impl Probe {
    /// A probe whose clock started at `start`.
    pub fn new(start: Instant) -> Self {
        Probe {
            start,
            state: Mutex::new(Counters::default()),
            changed: Condvar::new(),
            notes: Mutex::new(Vec::new()),
        }
    }

    /// The counters, even if another thread panicked while holding the lock (the spike prints what it has).
    fn lock(&self) -> MutexGuard<'_, Counters> {
        self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// A sentence from a host for the report.
    pub fn note(&self, text: String) {
        self.notes
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(text);
    }

    /// Every sentence the hosts added.
    pub fn notes(&self) -> Vec<String> {
        self.notes
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// The event loop is running and the host is about to install the tray.
    pub fn loop_running(&self) {
        self.lock().loop_ms = Some(self.start.elapsed().as_secs_f64() * 1000.0);
    }

    /// Milliseconds from the start to the loop running, if it was reported.
    pub fn loop_ms(&self) -> Option<f64> {
        self.lock().loop_ms
    }

    /// The host installed the tray icon.
    pub fn tray_ready(&self) {
        self.lock().tray_ms = Some(self.start.elapsed().as_secs_f64() * 1000.0);
        self.changed.notify_all();
    }

    /// The host drew the first frame of a window that was just brought up.
    pub fn first_frame(&self) {
        self.lock().ups += 1;
        self.changed.notify_all();
    }

    /// The host finished taking the UI down.
    pub fn down_done(&self) {
        self.lock().downs += 1;
        self.changed.notify_all();
    }

    /// Start to tray ready in milliseconds, waiting up to `timeout` for the host to get there.
    pub fn tray_ms(&self, timeout: Duration) -> Option<f64> {
        let deadline = Instant::now() + timeout;
        let mut guard = self.lock();
        // Wait until the tray is reported or the deadline passes
        while guard.tray_ms.is_none() {
            let left = deadline.saturating_duration_since(Instant::now());
            // No time left: the tray never came
            if left.is_zero() {
                return None;
            }
            guard = self
                .changed
                .wait_timeout(guard, left)
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .0;
        }
        guard.tray_ms
    }

    /// First frames reported so far.
    pub fn ups(&self) -> u64 {
        self.lock().ups
    }

    /// Downs reported so far.
    pub fn downs(&self) -> u64 {
        self.lock().downs
    }

    /// Waits until `ups() >= target` or `timeout`; true when the target was reached.
    pub fn wait_ups(&self, target: u64, timeout: Duration) -> bool {
        self.wait_for(|c| c.ups >= target, timeout)
    }

    /// Waits until `downs() >= target` or `timeout`; true when the target was reached.
    pub fn wait_downs(&self, target: u64, timeout: Duration) -> bool {
        self.wait_for(|c| c.downs >= target, timeout)
    }

    /// Waits for `done` to hold on the counters.
    fn wait_for(&self, done: impl Fn(&Counters) -> bool, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        let mut guard = self.lock();
        // Wait until the condition holds or the deadline passes
        while !done(&guard) {
            let left = deadline.saturating_duration_since(Instant::now());
            // No time left: report the miss
            if left.is_zero() {
                return false;
            }
            guard = self
                .changed
                .wait_timeout(guard, left)
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .0;
        }
        true
    }
}
