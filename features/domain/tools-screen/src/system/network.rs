//! The network monitor: checks the connection every few seconds through a probe, keeps the samples and the
//! connect / disconnect events, and writes the events to a log.
//!
//! Original: `NetworkMonitorViewModel`. Ported from: `$TS packages/core/src/services/network-monitor-service.ts`.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use sx_tools_data::network_monitor::{
    DISCONNECT_CONFIRMATION_MS, MONITOR_INTERVALS, MONITOR_RANGES, MONITOR_TARGETS, MonitorEvent,
    MonitorSample, MonitorStatus, MonitorSummary, PROBE_TIMEOUT_MS, add_event, disconnect_count,
    event_log_text, events_as_text, summarize_samples, trim_samples,
};

/// The answer of one check.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProbeResult {
    /// Whether an answer came.
    pub ok: bool,
    /// Round trip in milliseconds.
    pub latency_ms: Option<f64>,
}

/// One check of a target (every endpoint at once, the fastest answer wins).
pub trait Probe: Send + Sync {
    /// Checks the target with this id, waiting at most `timeout_ms`.
    fn check(&self, target_id: &str, timeout_ms: u64) -> ProbeResult;
}

/// The event log file.
pub trait EventLog: Send + Sync {
    /// Appends one line.
    fn append(&self, line: &str);
    /// Empties the log; `false` when it could not be.
    fn clear(&self) -> bool;
    /// Makes sure the file exists so it can be opened.
    fn ensure(&self) -> bool;
    /// Opens the file in the default program.
    fn open(&self);
}

/// What the window shows.
#[derive(Clone, Debug, PartialEq)]
pub struct MonitorView {
    /// Whether checks are running.
    pub monitoring: bool,
    /// `checking`, `connected`, `disconnected` or `paused`.
    pub status: &'static str,
    /// The chosen target.
    pub target_id: String,
    /// The chosen interval.
    pub interval_id: String,
    /// The chosen chart range.
    pub range_id: String,
    /// The tiles.
    pub summary: MonitorSummary,
    /// How many events are disconnects.
    pub disconnects: usize,
    /// The events, newest first.
    pub events: Vec<MonitorEvent>,
    /// The samples of the chosen range.
    pub chart: Vec<MonitorSample>,
    /// Minutes east of UTC for the event texts.
    pub offset_minutes: i64,
}

struct State {
    monitoring: bool,
    connected: Option<bool>,
    status: &'static str,
    target_id: String,
    interval_id: String,
    range_id: String,
    samples: Vec<MonitorSample>,
    events: Vec<MonitorEvent>,
    current: Option<MonitorSample>,
    busy: bool,
}

/// What wakes the UI after a change from another thread.
type Waker = Arc<dyn Fn() + Send + Sync>;

struct Inner {
    probe: Arc<dyn Probe>,
    now: Arc<dyn Fn() -> i64 + Send + Sync>,
    offset_minutes: i64,
    log: Mutex<Option<Arc<dyn EventLog>>>,
    waker: Mutex<Option<Waker>>,
    confirm_wait: Mutex<Duration>,
    generation: AtomicU64,
    state: Mutex<State>,
}

/// Locks, treating a poisoned lock as still usable (the data is plain state).
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The network monitor.
#[derive(Clone)]
pub struct NetworkMonitorService {
    inner: Arc<Inner>,
}

impl NetworkMonitorService {
    /// A monitor over `probe`; `now` reads the clock in epoch milliseconds.
    pub fn new(probe: Arc<dyn Probe>, now: Arc<dyn Fn() -> i64 + Send + Sync>, offset_minutes: i64) -> Self {
        Self {
            inner: Arc::new(Inner {
                probe,
                now,
                offset_minutes,
                log: Mutex::new(None),
                waker: Mutex::new(None),
                confirm_wait: Mutex::new(Duration::from_millis(DISCONNECT_CONFIRMATION_MS)),
                generation: AtomicU64::new(0),
                state: Mutex::new(State {
                    monitoring: false,
                    connected: None,
                    status: "checking",
                    target_id: MONITOR_TARGETS[0].id.to_owned(),
                    interval_id: "2".to_owned(),
                    range_id: "5m".to_owned(),
                    samples: Vec::new(),
                    events: Vec::new(),
                    current: None,
                    busy: false,
                }),
            }),
        }
    }

    /// Writes the events to `log` as well.
    pub fn with_log(self, log: Arc<dyn EventLog>) -> Self {
        *lock(&self.inner.log) = Some(log);
        self
    }

    /// Sets how long a failed check waits before it is repeated.
    pub fn with_confirm_wait(self, wait: Duration) -> Self {
        *lock(&self.inner.confirm_wait) = wait;
        self
    }

    /// Sets the callback that wakes the UI.
    pub fn set_waker(&self, waker: Waker) {
        *lock(&self.inner.waker) = Some(waker);
    }

    /// Wakes the UI when one is attached.
    fn wake(&self) {
        let waker = lock(&self.inner.waker).clone();
        // Only an attached UI has something to wake
        if let Some(wake) = waker {
            wake();
        }
    }

    /// The range's length in milliseconds; `None` for the session.
    fn range_ms(range_id: &str) -> Option<i64> {
        MONITOR_RANGES
            .iter()
            .find(|r| r.id == range_id)
            .and_then(|r| r.ms)
    }

    /// The current view.
    pub fn view(&self) -> MonitorView {
        let now = (self.inner.now)();
        let s = lock(&self.inner.state);
        let range = Self::range_ms(&s.range_id);
        MonitorView {
            monitoring: s.monitoring,
            status: s.status,
            target_id: s.target_id.clone(),
            interval_id: s.interval_id.clone(),
            range_id: s.range_id.clone(),
            summary: summarize_samples(&s.samples, s.current.as_ref(), range, now),
            disconnects: disconnect_count(&s.events),
            events: s.events.clone(),
            chart: sx_tools_data::network_monitor::samples_in_range(&s.samples, range, now),
            offset_minutes: self.inner.offset_minutes,
        }
    }

    /// One check; the result is recorded as a sample.
    fn check_once(&self) -> ProbeResult {
        // The probe runs without the state lock held, so the window can still read the numbers meanwhile
        let target = lock(&self.inner.state).target_id.clone();
        let result = self.inner.probe.check(&target, PROBE_TIMEOUT_MS);
        let time = (self.inner.now)();
        // A failed check has no latency, whatever the probe reported
        let sample = MonitorSample {
            time,
            ok: result.ok,
            latency_ms: result.latency_ms.filter(|_| result.ok),
        };
        // Record the sample and drop the ones older than the longest chart range
        let mut s = lock(&self.inner.state);
        s.samples.push(sample.clone());
        s.samples = trim_samples(&s.samples, time);
        s.current = Some(sample);
        result
    }

    /// Records a state change and writes it to the log.
    fn transition(&self, connected: bool) {
        let time = (self.inner.now)();
        // The event carries the new state for the log and the event list
        let status = if connected {
            MonitorStatus::Connected
        } else {
            MonitorStatus::Disconnected
        };
        let event = MonitorEvent { time, status };
        {
            let mut s = lock(&self.inner.state);
            s.connected = Some(connected);
            // The window's status line follows the connection state
            s.status = if connected { "connected" } else { "disconnected" };
            s.events = add_event(&s.events, event.clone());
        }
        let log = lock(&self.inner.log).clone();
        // The log is optional (sandbox runs have none)
        if let Some(log) = log {
            log.append(&event_log_text(&event, self.inner.offset_minutes));
        }
    }

    /// One round: check, confirm a failure once, then apply the state change.
    pub fn round(&self) {
        {
            let mut s = lock(&self.inner.state);
            // A slow check never overlaps the next one
            if s.busy {
                return;
            }
            s.busy = true;
        }
        let mut result = self.check_once();
        let known_down = lock(&self.inner.state).connected == Some(false);
        // A failed check on a line not known to be down is repeated once before it counts
        if !result.ok && !known_down {
            std::thread::sleep(*lock(&self.inner.confirm_wait));
            result = self.check_once();
        }
        let connected = lock(&self.inner.state).connected;
        // A good answer connects once or refreshes the status; a bad one disconnects once
        if result.ok && connected != Some(true) {
            self.transition(true);
        } else if result.ok {
            lock(&self.inner.state).status = "connected";
        } else if connected != Some(false) {
            self.transition(false);
        }
        lock(&self.inner.state).busy = false;
        self.wake();
    }

    /// Marks the monitor running; `false` when it already was.
    pub fn begin(&self) -> bool {
        {
            let mut s = lock(&self.inner.state);
            // Already running: nothing to start
            if s.monitoring {
                return false;
            }
            s.monitoring = true;
        }
        self.inner.generation.fetch_add(1, Ordering::SeqCst);
        self.wake();
        true
    }

    /// Whether the worker of this generation should still run.
    fn alive(&self, generation: u64) -> bool {
        lock(&self.inner.state).monitoring && self.inner.generation.load(Ordering::SeqCst) == generation
    }

    /// The chosen interval in milliseconds.
    fn interval_ms(&self) -> u64 {
        let id = lock(&self.inner.state).interval_id.clone();
        MONITOR_INTERVALS
            .iter()
            .find(|i| i.id == id)
            .map_or(2000, |i| i.ms)
    }

    /// Starts checking in the background until stopped.
    pub fn start(&self) {
        // Already running: nothing to start
        if !self.begin() {
            return;
        }
        let generation = self.inner.generation.load(Ordering::SeqCst);
        let me = self.clone();
        std::thread::spawn(move || {
            // Check, wait the interval in short steps so Pause is prompt, and stop when paused or restarted
            while me.alive(generation) {
                me.round();
                let mut waited = 0;
                // 100 ms steps; the interval is read again each step so a changed interval applies at once
                while waited < me.interval_ms() && me.alive(generation) {
                    std::thread::sleep(Duration::from_millis(100));
                    waited += 100;
                }
            }
        });
    }

    /// Pauses the checks.
    pub fn stop(&self) {
        {
            let mut s = lock(&self.inner.state);
            // Not running: nothing to pause
            if !s.monitoring {
                return;
            }
            s.monitoring = false;
            // Before the first answer the window says Paused
            if s.connected.is_none() {
                s.status = "paused";
            }
        }
        self.wake();
    }

    /// Chooses the target.
    pub fn set_target(&self, id: &str) {
        lock(&self.inner.state).target_id = id.to_owned();
        self.wake();
    }

    /// Chooses the check interval.
    pub fn set_interval(&self, id: &str) {
        lock(&self.inner.state).interval_id = id.to_owned();
        self.wake();
    }

    /// Chooses the chart range.
    pub fn set_range(&self, id: &str) {
        lock(&self.inner.state).range_id = id.to_owned();
        self.wake();
    }

    /// The text of Copy all; `None` without events.
    pub fn copy_text(&self) -> Option<String> {
        let s = lock(&self.inner.state);
        // Without events there is nothing to copy
        if s.events.is_empty() {
            return None;
        }
        Some(events_as_text(&s.events, self.inner.offset_minutes))
    }

    /// Empties the event list (and the log file when it can be emptied).
    pub fn clear_events(&self) {
        let log = lock(&self.inner.log).clone();
        // The events leave the window only when the log could be emptied
        if log.is_some_and(|l| !l.clear()) {
            return;
        }
        lock(&self.inner.state).events.clear();
        self.wake();
    }

    /// Opens the log file; `false` without one.
    pub fn open_log(&self) -> bool {
        let log = lock(&self.inner.log).clone();
        // No log file in sandbox runs
        let Some(log) = log else {
            return false;
        };
        // The file must exist before it can be opened
        if !log.ensure() {
            return false;
        }
        log.open();
        true
    }
}
