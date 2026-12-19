//! The scenario of card B0 and the numbers it records.
//!
//! Start, +30 s idle (S0), open and draw 5 s, close, +5 s, +30 s, +90 s, then N cycles of open (5 s) and close (5 s); the
//! footprint is recorded after cycle 2, 10 and N. The driver runs on its own thread and talks to the UI host only through
//! the [`Host`] trait and the [`Probe`] counters, so every variant is measured by the same code.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use crate::os;
use crate::probe::Probe;

/// What a variant must be able to do for the driver. Calls come from the driver thread and return at once; the host does
/// the work on its event-loop thread and reports back through the [`Probe`].
pub trait Host: Send + Sync {
    /// Brings the UI up: a window with text and one 1920×1080 texture. The host calls `Probe::first_frame` after its first frame.
    fn up(&self);
    /// Takes the UI down. The host calls `Probe::down_done` when the stack is dropped (or hidden, in the control variant).
    fn down(&self);
}

/// The times of one run; the defaults are the card's.
#[derive(Debug, Clone)]
pub struct Plan {
    /// Idle time after the start before S0 is read.
    pub s0_secs: f64,
    /// How long a window stays up.
    pub up_secs: f64,
    /// How long the UI stays down between cycles.
    pub down_secs: f64,
    /// Moments after the first Down (seconds) at which the footprint is read: +5, +30, +90.
    pub settle_secs: [f64; 3],
    /// Open/close cycles after the first Down.
    pub cycles: u32,
}

impl Default for Plan {
    fn default() -> Self {
        Plan {
            s0_secs: 30.0,
            up_secs: 5.0,
            down_secs: 5.0,
            settle_secs: [5.0, 30.0, 90.0],
            cycles: 50,
        }
    }
}

/// The metrics of a run by name (`None` = could not be measured) and plain sentences for the reader.
#[derive(Debug, Default)]
pub struct Outcome {
    /// Everything measured.
    pub metrics: BTreeMap<String, Option<f64>>,
    /// What the reader must know: a missing frame, a vmmap table, a deviation.
    pub notes: Vec<String>,
}

impl Outcome {
    /// Records `value` under `name`.
    fn put(&mut self, name: &str, value: Option<f64>) {
        self.metrics.insert(name.to_owned(), value);
    }
}

/// How long the driver waits for a host to answer one Up or Down before it records the miss and goes on.
const STEP_TIMEOUT: Duration = Duration::from_secs(20);

/// One progress line on stderr when `G0_TRACE` is set (for finding where a variant stalls; no effect on the numbers).
fn trace(text: &str) {
    // Only when asked for
    if std::env::var_os("G0_TRACE").is_some() {
        eprintln!("[g0 {:.1}s] {text}", crate::os::uptime_secs());
    }
}

/// Sleeps until `secs` seconds after `origin` (a moment already past returns at once).
fn sleep_until(origin: Instant, secs: f64) {
    let due = origin + Duration::from_secs_f64(secs.max(0.0));
    // The previous step may have taken longer than its slot
    if let Some(left) = due.checked_duration_since(Instant::now()) {
        std::thread::sleep(left);
    }
}

/// Asks the host to come up and returns the milliseconds until its first frame (`None` on a timeout).
fn timed_up(host: &dyn Host, probe: &Probe) -> Option<f64> {
    let target = probe.ups() + 1;
    let begun = Instant::now();
    host.up();
    // The host reports the first frame through the counter
    probe
        .wait_ups(target, STEP_TIMEOUT)
        .then(|| begun.elapsed().as_secs_f64() * 1000.0)
}

/// Asks the host to go down and returns the milliseconds until it says so (`None` on a timeout).
fn timed_down(host: &dyn Host, probe: &Probe) -> Option<f64> {
    let target = probe.downs() + 1;
    let begun = Instant::now();
    host.down();
    // The host reports the end of the Down through the counter
    probe
        .wait_downs(target, STEP_TIMEOUT)
        .then(|| begun.elapsed().as_secs_f64() * 1000.0)
}

/// The median of a list (the `ceil(n/2)`-th smallest, as in the plan's statistics); `None` for an empty list.
fn median(values: &[f64]) -> Option<f64> {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    // The nearest-rank median of P1
    let rank = sorted.len().div_ceil(2);
    // An empty list has no median
    if rank == 0 {
        None
    } else {
        sorted.get(rank - 1).copied()
    }
}

/// Runs the whole scenario against `host` and returns what it measured. `start` is the moment the process began.
pub fn run(host: &dyn Host, probe: &Probe, plan: &Plan, start: Instant) -> Outcome {
    let mut out = Outcome::default();
    // Step 1: start to tray ready
    let tray = probe.tray_ms(Duration::from_secs(30));
    out.put("start_to_tray_ms", tray);
    // The part of it before the tray work starts (hosts that do not report it leave it empty)
    out.put("start_to_loop_ms", probe.loop_ms());
    // The wait for the tray came back empty: say so, the gate line cannot be judged
    if tray.is_none() {
        out.notes
            .push("the host never reported the tray icon within 30 s".to_owned());
    }

    // Step 2: S0 after the idle time, before any window was ever opened
    sleep_until(start, plan.s0_secs);
    let s0 = os::snapshot();
    out.put("s0_mb", Some(s0.footprint_mb()));
    out.put("s0_threads", Some(f64::from(s0.threads)));
    out.notes
        .push(format!("vmmap at S0: {}", os::vmmap_categories().join(" | ")));

    trace("S0 read");
    // Step 3: the first Up is cold (fonts, device and texture are all new); its time is recorded apart from the cycles
    let cold = timed_up(host, probe);
    out.put("first_up_to_first_frame_ms", cold);
    // The window must have been drawn to count as Up
    if cold.is_none() {
        out.notes
            .push("the first Up produced no frame within 20 s".to_owned());
    }
    std::thread::sleep(Duration::from_secs_f64(plan.up_secs));
    let up = os::snapshot();
    out.put("up_mb", Some(up.footprint_mb()));
    out.put("up_threads", Some(f64::from(up.threads)));

    trace(&format!("first Up done: {cold:?} ms"));
    // Step 4: the first Down, then the footprint at +5, +30 and +90 s
    let down = timed_down(host, probe);
    out.put("first_down_ms", down);
    // A Down that never finished leaves the later numbers meaningless; the note tells the reader
    if down.is_none() {
        out.notes
            .push("the first Down did not finish within 20 s".to_owned());
    }
    let down_at = Instant::now();
    let mut window_start = None;
    // One reading per settle moment, in order
    for (index, label) in ["down_5s", "down_30s", "down_90s"].into_iter().enumerate() {
        sleep_until(down_at, plan.settle_secs[index]);
        let now = os::snapshot();
        trace(&format!("{label} read: {:.1} MB", now.footprint_mb()));
        out.put(&format!("{label}_mb"), Some(now.footprint_mb()));
        // The wake-up window runs from the +30 s reading to the +90 s reading (60 s with the card's times)
        if label == "down_30s" {
            window_start = Some((now, Instant::now()));
        }
        // The last reading closes the wake-up window and takes the vmmap table
        if label == "down_90s" {
            out.put("down_threads", Some(f64::from(now.threads)));
            // Wake-ups per second while Down: growth of the idle-wake-up counter over the window
            // The +30 s reading exists unless the settle times were given out of order
            if let Some((before, at)) = window_start {
                let secs = at.elapsed().as_secs_f64();
                let wakeups = now.idle_wakeups.saturating_sub(before.idle_wakeups) as f64;
                // A zero-length window would divide by zero: no rate then
                let (rate, cpu) = if secs > 0.0 {
                    (
                        Some(wakeups / secs),
                        Some((now.cpu_ms - before.cpu_ms) * 60.0 / secs),
                    )
                } else {
                    (None, None)
                };
                out.put("down_wakeups_per_s", rate);
                out.put("down_cpu_ms_per_min", cpu);
            }
            out.notes.push(format!(
                "vmmap after Down +90 s: {}",
                os::vmmap_categories().join(" | ")
            ));
        }
    }

    // Step 5: the cycles; the footprint is read at the end of the Down of cycle 2, 10 and the last
    let mut up_times = Vec::new();
    let mut down_times = Vec::new();
    let cycles_begin = os::snapshot();
    // One open/close cycle per round
    for cycle in 1..=plan.cycles {
        // The time to the first frame of this Up
        match timed_up(host, probe) {
            Some(ms) => up_times.push(ms),
            // A cycle without a frame is a note, not a silent gap
            None => out
                .notes
                .push(format!("cycle {cycle}: no first frame within 20 s")),
        }
        std::thread::sleep(Duration::from_secs_f64(plan.up_secs));
        // The time this Down took
        match timed_down(host, probe) {
            Some(ms) => down_times.push(ms),
            // Same for a Down that did not report
            None => out
                .notes
                .push(format!("cycle {cycle}: Down did not finish within 20 s")),
        }
        std::thread::sleep(Duration::from_secs_f64(plan.down_secs));
        trace(&format!(
            "cycle {cycle} done: up {:?} ms, down {:?} ms",
            up_times.last(),
            down_times.last()
        ));
        // The cycles whose end the card asks for
        if cycle == 2 || cycle == 10 || cycle == plan.cycles {
            out.put(&format!("cycle_{cycle}_mb"), Some(os::snapshot().footprint_mb()));
        }
    }
    let cycles_end = os::snapshot();

    // Step 6: the derived numbers
    let first_ten: Vec<f64> = up_times.iter().copied().take(10).collect();
    out.put("down_to_first_frame_p50_ms", median(&first_ten));
    out.put("down_to_first_frame_all_p50_ms", median(&up_times));
    out.put("down_time_p50_ms", median(&down_times));
    // No cycles, no per-cycle CPU time
    let cpu_per_cycle = if plan.cycles > 0 {
        Some((cycles_end.cpu_ms - cycles_begin.cpu_ms) / f64::from(plan.cycles))
    } else {
        None
    };
    out.put("cpu_ms_per_cycle", cpu_per_cycle);
    // The drift gate compares the last cycle with cycle 2
    let first = out.metrics.get("cycle_2_mb").copied().flatten();
    let last = out
        .metrics
        .get(&format!("cycle_{}_mb", plan.cycles))
        .copied()
        .flatten();
    // Both readings must exist and be different cycles for a drift to mean anything
    let drift = match (first, last) {
        (Some(first), Some(last)) if plan.cycles > 2 => Some(last - first),
        _ => None,
    };
    out.put("drift_mb", drift);
    out
}
