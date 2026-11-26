//! The network monitor's rules: targets, check intervals, chart ranges, the latency / availability tiles, the
//! connection events, and how the system `ping` is called and read.
//!
//! Original: `NetworkMonitorViewModel` + `NetworkMonitorProbe`.
//! Ported from: `$TS packages/core/src/features/tools/network-monitor/model.ts`.

use regex::Regex;

/// One probed host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MonitorEndpoint {
    /// Display name.
    pub name: &'static str,
    /// Address that is pinged.
    pub host: &'static str,
}

/// A selectable target; every endpoint is probed at once and the fastest answer counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MonitorTarget {
    /// Stable id.
    pub id: &'static str,
    /// Label in the list.
    pub label: &'static str,
    /// The hosts probed.
    pub endpoints: &'static [MonitorEndpoint],
}

const CLOUDFLARE: MonitorEndpoint = MonitorEndpoint {
    name: "Cloudflare",
    host: "1.1.1.1",
};
const GOOGLE: MonitorEndpoint = MonitorEndpoint {
    name: "Google DNS",
    host: "8.8.8.8",
};
const QUAD9: MonitorEndpoint = MonitorEndpoint {
    name: "Quad9",
    host: "9.9.9.9",
};

/// The targets of the window, the first is the default.
pub const MONITOR_TARGETS: [MonitorTarget; 4] = [
    MonitorTarget {
        id: "auto",
        label: "Automatic (recommended)",
        endpoints: &[CLOUDFLARE, GOOGLE, QUAD9],
    },
    MonitorTarget {
        id: "cloudflare",
        label: "Cloudflare (1.1.1.1)",
        endpoints: &[CLOUDFLARE],
    },
    MonitorTarget {
        id: "google",
        label: "Google DNS (8.8.8.8)",
        endpoints: &[GOOGLE],
    },
    MonitorTarget {
        id: "quad9",
        label: "Quad9 (9.9.9.9)",
        endpoints: &[QUAD9],
    },
];

/// A check interval.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MonitorInterval {
    /// Stable id.
    pub id: &'static str,
    /// Label in the list.
    pub label: &'static str,
    /// Milliseconds between checks.
    pub ms: u64,
}

/// The check intervals.
pub const MONITOR_INTERVALS: [MonitorInterval; 5] = [
    MonitorInterval {
        id: "1",
        label: "1 s",
        ms: 1000,
    },
    MonitorInterval {
        id: "2",
        label: "2 s",
        ms: 2000,
    },
    MonitorInterval {
        id: "5",
        label: "5 s",
        ms: 5000,
    },
    MonitorInterval {
        id: "10",
        label: "10 s",
        ms: 10_000,
    },
    MonitorInterval {
        id: "30",
        label: "30 s",
        ms: 30_000,
    },
];

/// A chart range; `ms` is `None` for the whole session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MonitorRange {
    /// Stable id.
    pub id: &'static str,
    /// Label in the list.
    pub label: &'static str,
    /// Length in milliseconds.
    pub ms: Option<i64>,
}

/// The chart ranges.
pub const MONITOR_RANGES: [MonitorRange; 5] = [
    MonitorRange {
        id: "5m",
        label: "Last 5 minutes",
        ms: Some(5 * 60_000),
    },
    MonitorRange {
        id: "15m",
        label: "Last 15 minutes",
        ms: Some(15 * 60_000),
    },
    MonitorRange {
        id: "1h",
        label: "Last hour",
        ms: Some(3_600_000),
    },
    MonitorRange {
        id: "6h",
        label: "Last 6 hours",
        ms: Some(6 * 3_600_000),
    },
    MonitorRange {
        id: "session",
        label: "Session",
        ms: None,
    },
];

/// The event list keeps this many entries.
pub const MAX_VISIBLE_EVENTS: usize = 1000;
/// Samples older than this are dropped.
pub const MAX_SAMPLE_AGE_MS: i64 = 24 * 3_600_000;
/// A failed check on a connected line is repeated once after this wait before it counts as a disconnect.
pub const DISCONNECT_CONFIRMATION_MS: u64 = 1000;
/// How long one ping waits.
pub const PROBE_TIMEOUT_MS: u64 = 2000;

/// One check.
#[derive(Clone, Debug, PartialEq)]
pub struct MonitorSample {
    /// Epoch milliseconds.
    pub time: i64,
    /// Whether an answer came.
    pub ok: bool,
    /// Round trip in milliseconds.
    pub latency_ms: Option<f64>,
}

/// The tiles' texts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MonitorSummary {
    /// Newest latency.
    pub current_text: String,
    /// Average latency of the successful checks.
    pub average_text: String,
    /// Share of successful checks.
    pub availability_text: String,
}

/// A number with at most `decimals` decimals and no trailing zeros (the original's `{0:0.##}`).
fn trimmed(value: f64, decimals: usize) -> String {
    let fixed = format!("{value:.decimals$}");
    // Drop the zeros after the point, and the point itself when nothing follows
    if fixed.contains('.') {
        fixed.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        fixed
    }
}

/// "12.3 ms" with the original's culture-invariant look.
pub fn format_latency(ms: f64) -> String {
    format!("{} ms", trimmed(ms, 2))
}

/// "99.5%" with at most one decimal.
pub fn format_availability(percent: f64) -> String {
    format!("{}%", trimmed(percent, 1))
}

/// The samples inside a range (all of them for the session).
pub fn samples_in_range(samples: &[MonitorSample], range_ms: Option<i64>, now: i64) -> Vec<MonitorSample> {
    // The session keeps everything; a range keeps what is newer than its start
    match range_ms {
        None => samples.to_vec(),
        Some(r) => samples.iter().filter(|s| s.time >= now - r).cloned().collect(),
    }
}

/// The tiles: the newest sample's latency, the average of the successful ones and the share of successful checks.
pub fn summarize_samples(
    samples: &[MonitorSample],
    current: Option<&MonitorSample>,
    range_ms: Option<i64>,
    now: i64,
) -> MonitorSummary {
    let visible = samples_in_range(samples, range_ms, now);
    let latencies: Vec<f64> = visible
        .iter()
        .filter(|s| s.ok)
        .filter_map(|s| s.latency_ms)
        .collect();
    let dash = || "—".to_owned();
    MonitorSummary {
        // Only a successful newest sample has a current latency
        current_text: current
            .filter(|c| c.ok)
            .and_then(|c| c.latency_ms)
            .map_or_else(dash, format_latency),
        // No successful check, no average
        average_text: if latencies.is_empty() {
            dash()
        } else {
            format_latency(latencies.iter().sum::<f64>() / latencies.len() as f64)
        },
        // No check in range, no availability
        availability_text: if visible.is_empty() {
            dash()
        } else {
            let ok = visible.iter().filter(|s| s.ok).count();
            format_availability(ok as f64 * 100.0 / visible.len() as f64)
        },
    }
}

/// Samples older than 24 hours are dropped.
pub fn trim_samples(samples: &[MonitorSample], now: i64) -> Vec<MonitorSample> {
    samples
        .iter()
        .filter(|s| s.time >= now - MAX_SAMPLE_AGE_MS)
        .cloned()
        .collect()
}

/// A connection state change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MonitorStatus {
    /// The line answers again.
    Connected,
    /// The line stopped answering.
    Disconnected,
}

/// One entry of the event list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MonitorEvent {
    /// Epoch milliseconds.
    pub time: i64,
    /// What happened.
    pub status: MonitorStatus,
}

/// Newest first, at most 1000 (original: `Events.Insert(0)` and the trim).
pub fn add_event(events: &[MonitorEvent], event: MonitorEvent) -> Vec<MonitorEvent> {
    // The newest event goes first, the older ones follow, the cap cuts the tail
    let mut out = Vec::with_capacity(events.len().min(MAX_VISIBLE_EVENTS) + 1);
    out.push(event);
    out.extend_from_slice(events);
    out.truncate(MAX_VISIBLE_EVENTS);
    out
}

/// Year, month, day of a day count since 1970-01-01 (proleptic Gregorian, Hinnant's algorithm).
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    // Year of the era, then the day of the year counted from March
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    // Months March..February map back to 3..14
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// `yyyy-MM-dd HH:mm:ss - Status.` in local time (the log file line and "Copy all").
pub fn event_log_text(event: &MonitorEvent, offset_minutes: i64) -> String {
    // Shift to local time, split into days and the time of day
    let local = event.time + offset_minutes * 60_000;
    let secs = local.div_euclid(1000);
    let (y, mo, d) = civil_from_days(secs.div_euclid(86_400));
    let in_day = secs.rem_euclid(86_400);
    // The log's English status word
    let status = match event.status {
        MonitorStatus::Connected => "Connected",
        MonitorStatus::Disconnected => "Disconnected",
    };
    format!(
        "{y:04}-{mo:02}-{d:02} {:02}:{:02}:{:02} - {status}.",
        in_day / 3600,
        in_day % 3600 / 60,
        in_day % 60
    )
}

/// Copy all: oldest first, one line each.
pub fn events_as_text(events: &[MonitorEvent], offset_minutes: i64) -> String {
    events
        .iter()
        .rev()
        .map(|e| event_log_text(e, offset_minutes))
        .collect::<Vec<_>>()
        .join("\n")
}

/// How many events are disconnects.
pub fn disconnect_count(events: &[MonitorEvent]) -> usize {
    events
        .iter()
        .filter(|e| e.status == MonitorStatus::Disconnected)
        .count()
}

/// The platforms whose `ping` differs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PingPlatform {
    /// Windows: `-n`, `-w` in ms.
    Windows,
    /// macOS: `-c`, `-W` in ms.
    Macos,
    /// Linux: `-c`, `-W` in whole seconds.
    Linux,
}

/// The system `ping` for one echo: Windows waits `-w` ms, macOS `-W` ms, Linux `-W` whole seconds (at least 1).
pub fn ping_args(platform: PingPlatform, host: &str, timeout_ms: u64) -> Vec<String> {
    // Each OS spells the count and the timeout its own way
    let (count, wait, value) = match platform {
        PingPlatform::Windows => ("-n", "-w", timeout_ms),
        PingPlatform::Macos => ("-c", "-W", timeout_ms),
        PingPlatform::Linux => ("-c", "-W", timeout_ms.div_ceil(1000).max(1)),
    };
    vec![
        count.into(),
        "1".into(),
        wait.into(),
        value.to_string(),
        host.into(),
    ]
}

/// The round trip in a `ping` answer, in any language: the number after `time=`, `time<`, `Zeit=`, … in front of `ms`.
/// "<1ms" counts as 1. `None` when the output has no reply (timeout, unreachable).
pub fn parse_ping_latency(output: &str) -> Option<f64> {
    // "=12.3 ms", "=12ms", "<1ms" (the unit may touch the number) after any word
    let re = Regex::new(r"(?i)[=<]\s*(\d+(?:[.,]\d+)?)\s*ms\b").ok()?;
    let found = re.captures(output)?.get(1)?.as_str();
    // Some locales write a decimal comma
    let value: f64 = found.replace(',', ".").parse().ok()?;
    value.is_finite().then_some(value)
}

/// The chart's drawing data.
#[derive(Clone, Debug, PartialEq)]
pub struct ChartGeometry {
    /// SVG path of the latency line (a failed check starts a new segment).
    pub path: String,
    /// X positions of failed checks.
    pub failures: Vec<f64>,
    /// The latency at the top of the chart, rounded up to a tidy value.
    pub max_latency: f64,
}

/// A tidy axis maximum: the next of 10, 20, 50, 100, 200, 500, … at or above the value.
pub fn nice_max(value: f64) -> f64 {
    // A non-number has no tidy maximum; the smallest step keeps the chart drawable
    if !value.is_finite() {
        return 10.0;
    }
    let mut scale = 1.0;
    // Grow by decades until a step fits
    loop {
        // Try each step of this decade
        for step in [10.0, 20.0, 50.0] {
            // The first step that reaches the value is the tidy maximum
            if step * scale >= value {
                // Found
                return step * scale;
            }
        }
        scale *= 10.0;
    }
}

/// Rounds to two decimals like the TS `Math.round(v * 100) / 100`.
fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// Lays the samples of a range out in a `width` × `height` box: time left to right, latency bottom to top.
pub fn chart_geometry(
    samples: &[MonitorSample],
    now: i64,
    range_ms: Option<i64>,
    width: f64,
    height: f64,
) -> ChartGeometry {
    // The session range spans from the first sample to now
    let start = range_ms.map_or_else(|| samples.first().map_or(now, |s| s.time), |r| now - r);
    let span = (now - start).max(1) as f64;
    let top = samples
        .iter()
        .filter(|s| s.ok)
        .map(|s| s.latency_ms.unwrap_or(0.0))
        .fold(1.0, f64::max);
    let max_latency = nice_max(top);
    let x = |time: i64| round2((time - start) as f64 / span * width);
    let y = |ms: f64| round2(height - ms.min(max_latency) / max_latency * height);
    let mut path = String::new();
    let mut drawing = false;
    let mut failures = Vec::new();
    // A good sample extends the line; a failed one breaks it and leaves a marker
    for sample in samples {
        // A good sample extends the line; a failed one breaks it
        if let (true, Some(ms)) = (sample.ok, sample.latency_ms) {
            path.push_str(&format!(
                "{}{},{}",
                if drawing { "L" } else { "M" },
                x(sample.time),
                y(ms)
            ));
            drawing = true;
        } else {
            drawing = false;
            failures.push(x(sample.time));
        }
    }
    ChartGeometry {
        path,
        failures,
        max_latency,
    }
}
