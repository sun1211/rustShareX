//! Pure log rules: the line format and the file sink's rotation plan.
//! Ported from: `$TS packages/core/src/log/buffer.ts` (`formatLogLine`) and `packages/node/src/file-log-sink.ts`.

use serde::{Deserialize, Serialize};

/// Severity, as in the `$TS` facade.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    /// Detail for developers.
    Debug,
    /// Normal events.
    Info,
    /// Something went wrong but the app goes on.
    Warn,
    /// A failure.
    Error,
}

impl LogLevel {
    /// Upper-case name, as printed.
    pub fn label(self) -> &'static str {
        match self {
            Self::Debug => "DEBUG",
            Self::Info => "INFO",
            Self::Warn => "WARN",
            Self::Error => "ERROR",
        }
    }
}

/// Only these keys may appear in a log context: no paths, URLs, titles, file names or any user content. Unknown keys
/// in the params are dropped by deserialisation.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogContext {
    /// Task id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task_id: Option<String>,
    /// Job type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job_type: Option<String>,
    /// Destination id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub destination_id: Option<String>,
    /// Duration in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    /// HTTP status.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<u16>,
    /// Process exit code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    /// A count.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<u64>,
    /// Feature id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature: Option<String>,
    /// Kind of something.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
}

impl LogContext {
    /// `key=value` pairs of the keys that are set, in the declaration order of the `$TS` interface.
    fn pairs(&self) -> Vec<String> {
        // Every key with its value as text, in the declaration order.
        let fields: [(&str, Option<String>); 9] = [
            ("taskId", self.task_id.clone()),
            ("jobType", self.job_type.clone()),
            ("destinationId", self.destination_id.clone()),
            ("durationMs", self.duration_ms.map(|v| v.to_string())),
            ("status", self.status.map(|v| v.to_string())),
            ("exitCode", self.exit_code.map(|v| v.to_string())),
            ("count", self.count.map(|v| v.to_string())),
            ("feature", self.feature.clone()),
            ("kind", self.kind.clone()),
        ];
        // Each key that is set becomes `name=value`; strings are printed bare, as `String(value)` does.
        fields
            .into_iter()
            .filter_map(|(name, value)| value.map(|v| format!("{name}={v}")))
            .collect()
    }
}

/// `new Date(ms).toISOString()`: `2024-01-02T03:04:05.000Z`.
pub fn iso_time(ms: i64) -> String {
    // Split into whole days and the time of day; `div_euclid` keeps times before 1970 right.
    let days = ms.div_euclid(86_400_000);
    let of_day = ms.rem_euclid(86_400_000);
    let (hour, minute, second, milli) = (
        of_day / 3_600_000,
        of_day / 60_000 % 60,
        of_day / 1000 % 60,
        of_day % 1000,
    );
    // Days since 1970-01-01 to a calendar date (Howard Hinnant's `civil_from_days`).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let mp = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * mp + 2) / 5 + 1;
    // March-based month numbers back to January-based.
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{milli:03}Z")
}

/// One line per entry: ISO time, level, message and the allowed context keys (`key=value`).
pub fn format_log_line(level: LogLevel, message: &str, context: &LogContext, time_ms: i64) -> String {
    let pairs = context.pairs();
    // The level is padded to five characters so the messages line up.
    let head = format!("{} {:<5} {message}", iso_time(time_ms), level.label());
    // No context keys: no trailing space.
    if pairs.is_empty() {
        return head;
    }
    format!("{head} {}", pairs.join(" "))
}

/// One step of writing a batch to the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chunk {
    /// Rotate the live file before appending this text.
    pub rotate_first: bool,
    /// The text to append.
    pub text: String,
}

/// Splits `lines` into appends and rotations: the live file rotates between lines once it has reached `max_bytes`
/// (a file may run over the limit by one line, as in `$TS`). `size` is the live file's size before the batch.
pub fn plan_writes(mut size: u64, max_bytes: u64, lines: &[String]) -> Vec<Chunk> {
    let mut chunks: Vec<Chunk> = Vec::new();
    let mut gathered = String::new();
    let mut rotate_next = false;
    // Each queued line, in order.
    for line in lines {
        // The live file is full: what is gathered goes in first, then the file rotates.
        if size >= max_bytes {
            // Only when something was gathered, or a rotation is still owed to an earlier gap.
            if !gathered.is_empty() || rotate_next {
                chunks.push(Chunk {
                    rotate_first: rotate_next,
                    text: std::mem::take(&mut gathered),
                });
            }
            rotate_next = true;
            size = 0;
        }
        gathered.push_str(line);
        size += line.len() as u64;
    }
    // The rest of the batch.
    if !gathered.is_empty() {
        chunks.push(Chunk {
            rotate_first: rotate_next,
            text: gathered,
        });
    }
    chunks
}
