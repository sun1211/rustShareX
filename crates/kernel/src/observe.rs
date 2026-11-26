//! Logging and tracing helpers: the redacting layer, sinks, the debug-log buffer and perf marks
//! (convention §13, architect §15).
//!
//! Original: none (new architecture). Ported from: `$TS packages/core/src/log/{log,buffer}.ts` (allow-listed
//! context, redaction before every sink, ring buffer) and `$TS apps/desktop/src/main/perf-trace.ts`.

use crate::redact::redact;
use std::collections::VecDeque;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;
use tracing::field::{Field, Visit};
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::Layer;
use tracing_subscriber::layer::Context;
use tracing_subscriber::registry::LookupSpan;

/// The only field names that may reach a sink. Everything else (paths, URLs, titles, clipboard or OCR text,
/// process names, custom uploader input) is dropped by the layer, however a caller spelled it.
pub const ALLOWED_FIELDS: &[&str] = &[
    "task_id",
    "job_type",
    "step",
    "destination_id",
    "status",
    "duration_ms",
    "bytes",
    "width",
    "height",
    "error_kind",
    "kind",
    "exit_code",
    "count",
    "feature",
    "os",
    "app_version",
    "command",
    "origin",
    "outcome",
    "depth",
    "event",
];

/// Longest value kept for an allowed field; a longer one is cut so a field cannot smuggle a document through.
const MAX_FIELD_CHARS: usize = 200;

/// One log record after redaction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogEntry {
    /// Severity.
    pub level: Level,
    /// The message, redacted.
    pub message: String,
    /// Allow-listed fields in the order they were recorded.
    pub fields: Vec<(&'static str, String)>,
    /// Unix time in milliseconds.
    pub time_ms: u64,
}

/// A destination for log entries (memory, ring buffer, file sink of R5-08).
pub trait LogSink: Send + Sync {
    /// Receives an already redacted entry.
    fn write(&self, entry: &LogEntry);
}

/// Collects the fields of one event, keeping only the allowed ones.
#[derive(Default)]
struct Collector {
    message: String,
    fields: Vec<(&'static str, String)>,
}

impl Collector {
    fn keep(&mut self, field: &Field, value: String) {
        // The allow list decides; unknown names are dropped without a trace.
        if let Some(name) = ALLOWED_FIELDS.iter().find(|n| **n == field.name()) {
            // Values pass through the redactor too, in case a secret was put in an allowed field.
            let mut text = redact(&value);
            // Cut by characters, never in the middle of one.
            if text.chars().count() > MAX_FIELD_CHARS {
                text = text.chars().take(MAX_FIELD_CHARS).collect();
            }
            self.fields.push((name, text));
        }
    }
}

impl Visit for Collector {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        // The message is the field called `message`; its text is redacted when the entry is built.
        if field.name() == "message" {
            self.message = format!("{value:?}");
        } else {
            self.keep(field, format!("{value:?}"));
        }
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        // Plain strings arrive here without the quotes Debug would add.
        if field.name() == "message" {
            value.clone_into(&mut self.message);
        } else {
            self.keep(field, value.to_owned());
        }
    }

    fn record_i64(&mut self, field: &Field, value: i64) {
        self.keep(field, value.to_string());
    }

    fn record_u64(&mut self, field: &Field, value: u64) {
        self.keep(field, value.to_string());
    }

    fn record_bool(&mut self, field: &Field, value: bool) {
        self.keep(field, value.to_string());
    }
}

/// The `tracing` layer that runs before every sink: redacts the message, keeps only allow-listed fields.
pub struct RedactingLayer {
    sinks: Vec<Arc<dyn LogSink>>,
    now: Arc<dyn Fn() -> u64 + Send + Sync>,
}

impl RedactingLayer {
    /// A layer writing to `sinks`; `now` gives unix milliseconds (injected so tests are deterministic).
    pub fn new(sinks: Vec<Arc<dyn LogSink>>, now: Arc<dyn Fn() -> u64 + Send + Sync>) -> Self {
        Self { sinks, now }
    }
}

impl<S: Subscriber + for<'a> LookupSpan<'a>> Layer<S> for RedactingLayer {
    fn on_event(&self, event: &Event<'_>, _ctx: Context<'_, S>) {
        let mut collector = Collector::default();
        event.record(&mut collector);
        let entry = LogEntry {
            level: *event.metadata().level(),
            message: redact(&collector.message),
            fields: collector.fields,
            time_ms: (self.now)(),
        };
        // Every sink gets the same redacted entry.
        for sink in &self.sinks {
            sink.write(&entry);
        }
    }
}

/// Keeps every entry; for tests and the control channel.
#[derive(Clone, Default)]
pub struct MemorySink {
    entries: Arc<Mutex<Vec<LogEntry>>>,
}

impl MemorySink {
    /// An empty sink.
    pub fn new() -> Self {
        Self::default()
    }

    /// A copy of what was written, oldest first.
    pub fn entries(&self) -> Vec<LogEntry> {
        self.entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl LogSink for MemorySink {
    fn write(&self, entry: &LogEntry) {
        self.entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(entry.clone());
    }
}

/// Days since 1970-01-01 → (year, month, day) in the proleptic Gregorian calendar.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    // Shift to a March-based year so leap days fall at the end (Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    // March-based months: Mar..Dec are 3..12, Jan and Feb follow.
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// `2024-01-02T03:04:05.000Z LEVEL message key=value …`, the line of the debug-log window.
pub fn format_line(entry: &LogEntry) -> String {
    let ms = i64::try_from(entry.time_ms).unwrap_or(i64::MAX);
    let (year, month, day) = civil_from_days(ms.div_euclid(86_400_000));
    let in_day = ms.rem_euclid(86_400_000);
    let mut line = format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z {:<5} {}",
        in_day / 3_600_000,
        in_day / 60_000 % 60,
        in_day / 1000 % 60,
        in_day % 1000,
        entry.level.as_str(),
        entry.message
    );
    // Allowed fields follow the message as `key=value`.
    for (key, value) in &entry.fields {
        let _ = write!(line, " {key}={value}");
    }
    line
}

/// Handle returned by [`LogBuffer::subscribe`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Subscription(u64);

type Listener = Box<dyn Fn(&str) + Send + Sync>;

#[derive(Default)]
struct BufferState {
    lines: VecDeque<String>,
    listeners: Vec<(u64, Listener)>,
    next: u64,
}

/// A sink that keeps the last `capacity` lines for the debug-log window and tells subscribers about new ones.
#[derive(Clone)]
pub struct LogBuffer {
    capacity: usize,
    state: Arc<Mutex<BufferState>>,
}

impl LogBuffer {
    /// A buffer keeping at most `capacity` lines (at least one).
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            state: Arc::default(),
        }
    }

    /// All kept lines, oldest first.
    pub fn lines(&self) -> Vec<String> {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.lines.iter().cloned().collect()
    }

    /// Calls `listener` with every new line until unsubscribed.
    pub fn subscribe(&self, listener: impl Fn(&str) + Send + Sync + 'static) -> Subscription {
        // Listeners get every new line, newest last.
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.next += 1;
        let id = state.next;
        state.listeners.push((id, Box::new(listener)));
        Subscription(id)
    }

    /// Stops calling the listener of `subscription`.
    pub fn unsubscribe(&self, subscription: Subscription) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.listeners.retain(|(id, _)| *id != subscription.0);
    }
}

impl LogSink for LogBuffer {
    fn write(&self, entry: &LogEntry) {
        let line = format_line(entry);
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.lines.push_back(line.clone());
        // The window shows the recent history only.
        while state.lines.len() > self.capacity {
            state.lines.pop_front();
        }
        // Every subscriber hears the line.
        for (_, listener) in &state.listeners {
            listener(&line);
        }
    }
}

/// Opt-in timing trace (`SHAREX_PERF=1`). Disabled, every call is a no-op and nothing is measured or written
/// (convention §13: no user content, no timing data unless asked for).
pub struct Perf {
    enabled: bool,
    start: Instant,
    marks: Mutex<Vec<(&'static str, f64)>>,
    out: Mutex<Box<dyn std::io::Write + Send>>,
    file: Option<PathBuf>,
}

impl Perf {
    /// A trace that is `enabled` or not, writing lines to `out` and, when given, appending them to `file`.
    pub fn new(enabled: bool, out: Box<dyn std::io::Write + Send>, file: Option<PathBuf>) -> Self {
        Self {
            enabled,
            start: Instant::now(),
            marks: Mutex::new(Vec::new()),
            out: Mutex::new(out),
            file,
        }
    }

    /// Reads `SHAREX_PERF` (`1` turns it on) and `SHAREX_PERF_FILE`; the lines go to stderr.
    pub fn from_env() -> Self {
        let enabled = std::env::var("SHAREX_PERF").is_ok_and(|v| v == "1");
        let file = std::env::var_os("SHAREX_PERF_FILE")
            .filter(|f| !f.is_empty())
            .map(PathBuf::from);
        Self::new(enabled, Box::new(std::io::stderr()), file)
    }

    /// True when the trace is on, so callers can skip building a mark that would be thrown away.
    pub fn enabled(&self) -> bool {
        self.enabled
    }

    fn now_ms(&self) -> f64 {
        self.start.elapsed().as_secs_f64() * 1000.0
    }

    fn emit(&self, line: &str) {
        // Writing is best effort: a trace must never break the app.
        let _ = writeln!(self.out.lock().unwrap_or_else(PoisonError::into_inner), "{line}");
        // The optional file gets the same line, appended.
        if let Some(path) = &self.file
            && let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path)
        {
            let _ = writeln!(f, "{line}");
        }
    }

    /// Records a named point in time.
    pub fn mark(&self, name: &'static str) {
        // Disabled in normal runs: nothing is measured or written.
        if !self.enabled {
            return;
        }
        let now = self.now_ms();
        self.marks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((name, now));
        self.emit(&format!("[perf] +{now:.1}ms {name}"));
    }

    /// Records a mark and the time since the earlier mark `since` (unknown: a plain mark).
    pub fn since(&self, name: &'static str, since: &'static str) {
        // Disabled in normal runs.
        if !self.enabled {
            return;
        }
        let now = self.now_ms();
        let earlier = {
            let mut marks = self.marks.lock().unwrap_or_else(PoisonError::into_inner);
            marks.push((name, now));
            marks.iter().find(|(n, _)| *n == since).map(|(_, t)| *t)
        };
        // Without the earlier mark only the absolute time is known.
        match earlier {
            Some(start) => self.emit(&format!(
                "[perf] +{now:.1}ms {name} ({:.1}ms since {since})",
                now - start
            )),
            None => self.emit(&format!("[perf] +{now:.1}ms {name}")),
        }
    }

    /// Runs `step` and logs how long it took, also when it panics.
    pub fn time<T>(&self, name: &'static str, step: impl FnOnce() -> T) -> T {
        // Disabled in normal runs: just run the step.
        if !self.enabled {
            return step();
        }
        let started = self.now_ms();
        /// Logs the duration when dropped, so a failing step still shows.
        struct Report<'a>(&'a Perf, &'static str, f64);
        impl Drop for Report<'_> {
            fn drop(&mut self) {
                let now = self.0.now_ms();
                self.0.emit(&format!(
                    "[perf] +{now:.1}ms {} took {:.1}ms",
                    self.1,
                    now - self.2
                ));
            }
        }
        let _report = Report(self, name, started);
        step()
    }
}
