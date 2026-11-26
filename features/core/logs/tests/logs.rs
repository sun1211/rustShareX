//! The logs feature on the kernel's test harness with the fake platform.
//! Ported from: `$TS packages/core/test/log/{buffer,redact}.test.ts`, `packages/node/test/file-log-sink.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_feature_logs::{LogContext, LogLevel, Logs, LogsState, format_log_line, iso_time};
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_platform::fs::FileSystem;

/// A started kernel and its file system.
struct Rig {
    k: TestKernel,
    fs: Arc<dyn FileSystem>,
}

/// A kernel with the feature installed.
fn rig() -> Rig {
    let p = fake_platform();
    let fs = Arc::clone(&p.fs);
    let k = TestKernel::with(KernelBuilder::new().add(Logs::new(&p)))
        .platform(p)
        .start()
        .unwrap();
    Rig { k, fs }
}

impl Rig {
    /// Dispatches as the UI and returns the output.
    fn ui(&mut self, id: &str, params: Value) -> Value {
        self.k.dispatch_as(Origin::Ui, id, params).unwrap().output
    }

    /// The state.
    fn state(&self) -> LogsState {
        self.k.view().get::<LogsState>().unwrap().clone()
    }

    /// Logs `message` at `info`.
    fn info(&mut self, message: &str, time_ms: i64) {
        self.ui(
            "logs.write",
            json!({ "level": "info", "message": message, "timeMs": time_ms }),
        );
    }

    /// The text of a file.
    fn text(&self, path: &str) -> String {
        String::from_utf8(self.fs.read(Path::new(path)).unwrap()).unwrap()
    }
}

/// Covers: [F-APP-21][S-SHELL-07]
#[test]
fn formats_time_level_message_and_only_the_context_keys_that_are_set() {
    let ctx = LogContext {
        count: Some(2),
        feature: Some("upload".into()),
        ..LogContext::default()
    };
    // 2024-01-02T03:04:05.000Z
    let ms = 1_704_164_645_000;
    assert_eq!(
        format_log_line(LogLevel::Warn, "Upload failed", &ctx, ms),
        "2024-01-02T03:04:05.000Z WARN  Upload failed count=2 feature=upload"
    );
    assert_eq!(
        format_log_line(LogLevel::Info, "Ready", &LogContext::default(), 0),
        "1970-01-01T00:00:00.000Z INFO  Ready"
    );
}

/// Covers: [F-APP-21]
#[test]
fn iso_time_handles_leap_days_milliseconds_and_the_far_past() {
    assert_eq!(iso_time(951_782_400_000 + 123), "2000-02-29T00:00:00.123Z");
    assert_eq!(iso_time(-1), "1969-12-31T23:59:59.999Z");
    assert_eq!(iso_time(4_102_444_799_999), "2099-12-31T23:59:59.999Z");
}

/// Covers: [S-SHELL-07]
#[test]
fn keeps_the_last_lines_and_the_revision_advances_per_line() {
    let mut r = rig();
    r.ui("logs.configure", json!({ "capacity": 3 }));
    let before = r.state().revision;
    // Four lines into a window of three.
    for n in 1..=4 {
        r.info(&format!("m{n}"), 0);
    }
    let s = r.state();
    assert_eq!(s.lines.len(), 3);
    assert!(
        s.lines
            .iter()
            .zip(["m2", "m3", "m4"])
            .all(|(l, m)| l.ends_with(m))
    );
    // Four lines, four revisions: a window subscribed to the state hears every line.
    assert_eq!(s.revision - before, 4);
    // Capacity is clamped to at least one, and shrinking drops the oldest at once.
    r.ui("logs.configure", json!({ "capacity": 0 }));
    assert_eq!((r.state().capacity, r.state().lines.len()), (1, 1));
    r.ui("logs.clear", json!(null));
    assert_eq!(r.state().count, 0);
}

/// Covers: [F-APP-21]
#[test]
fn secrets_in_a_message_never_reach_the_lines_or_the_file() {
    // The file sink on, so both outputs exist.
    let mut r = rig();
    r.ui(
        "logs.configure",
        json!({ "fileEnabled": true, "filePath": "/logs/app.log" }),
    );
    r.info(
        "request failed Authorization: Bearer abcdef0123456789 password=hunter2 sk-ABCDEFGHIJKLMNOPQRSTUV",
        0,
    );
    r.k.settle().unwrap();
    let line = r.state().lines[0].clone();
    // Both the window line and the file text are clean.
    for text in [line, r.text("/logs/app.log")] {
        assert!(
            !text.contains("abcdef0123456789") && !text.contains("hunter2") && !text.contains("sk-ABCDEF")
        );
        assert!(text.contains("[redacted]"));
    }
}

/// Covers: [S-SHELL-07]
#[test]
fn context_keys_outside_the_allow_list_are_dropped() {
    let mut r = rig();
    r.ui(
        "logs.write",
        json!({ "level": "error", "message": "x", "context": { "count": 1, "path": "/home/u/secret.png", "url": "https://h" } }),
    );
    let line = r.state().lines[0].clone();
    assert!(line.ends_with("ERROR x count=1"), "{line}");
    // A level outside the four is refused.
    assert!(
        r.k.dispatch_as(
            Origin::Ui,
            "logs.write",
            json!({ "level": "fatal", "message": "x" })
        )
        .is_err()
    );
}

/// Covers: [F-APP-21]
#[test]
fn disabled_logging_records_nothing_anywhere() {
    // Disabled, even with the file sink on.
    let mut r = rig();
    r.ui(
        "logs.configure",
        json!({ "disabled": true, "fileEnabled": true, "filePath": "/logs/app.log" }),
    );
    let out = r.ui("logs.write", json!({ "level": "info", "message": "x" }));
    r.k.settle().unwrap();
    assert_eq!(out["recorded"], false);
    assert_eq!(r.state().count, 0);
    assert!(r.fs.read(Path::new("/logs/app.log")).is_err());
}

/// Covers: [F-APP-21]
#[test]
fn lines_go_to_the_file_as_json_in_order() {
    let mut r = rig();
    r.ui(
        "logs.configure",
        json!({ "fileEnabled": true, "filePath": "/logs/app.log" }),
    );
    // Five lines before the flush command runs: they form one batch.
    for n in 0..5 {
        r.info(&format!("entry {n}"), n);
    }
    r.k.settle().unwrap();
    let text = r.text("/logs/app.log");
    let times: Vec<i64> = text
        .lines()
        .map(|l| {
            serde_json::from_str::<Value>(l).unwrap()["time"]
                .as_i64()
                .unwrap()
        })
        .collect();
    assert_eq!(times, [0, 1, 2, 3, 4]);
    assert_eq!(r.state().written, 5);
    assert!(r.state().pending.is_empty());
    // File sink without a path is refused.
    assert!(
        r.k.dispatch_as(Origin::Ui, "logs.configure", json!({ "fileEnabled": true }))
            .is_err()
    );
}

/// Covers: [F-APP-21]
#[test]
fn a_nearly_full_file_rotates_at_the_right_line_and_the_oldest_is_dropped() {
    let mut r = rig();
    r.fs.write_atomic(Path::new("/logs/app.log"), " ".repeat(150).as_bytes(), false)
        .unwrap();
    r.ui(
        "logs.configure",
        json!({ "fileEnabled": true, "filePath": "/logs/app.log", "maxBytes": 200, "keep": 1 }),
    );
    // Four lines of about 50 bytes each cross the limit.
    for n in 0..4 {
        r.info(&format!("entry {n}"), n);
    }
    r.k.settle().unwrap();
    // The first line fit the old file, which then ran over the limit and was rotated before the second.
    let rotated = r.text("/logs/app.log.1");
    assert!(rotated.trim_end().ends_with("\"time\":0}"), "{rotated}");
    let live = r.text("/logs/app.log");
    assert!(live.lines().next().unwrap().contains("\"time\":1"));
    assert_eq!(live.lines().count(), 3);
    // A later full file replaces `.1` (keep = 1: nothing older survives).
    for n in 10..14 {
        r.info(&format!("entry {n}"), n);
        r.k.settle().unwrap();
    }
    assert!(r.fs.stat(Path::new("/logs/app.log.2")).is_err());
}
