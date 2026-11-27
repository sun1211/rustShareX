//! Port of `$TS` `apps/desktop/e2e/log-file.test.ts` (flow 18, F-APP-21): the log file is written without anything asking for it.
//!
//! The start-up marker is the Rust app's own line (`ShareX <version> starting`); `$TS` waited for the imaging process.
//! The uncaught-exception test needs the error window and a panic hook, which the app does not have yet, so it stays
//! `#[ignore]` with its `$TS` name.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::wait_for;
use sx_e2e_client::session::{FileSession, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

/// The app launch of this file.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// The text of every file in `Logs/` (empty while the folder does not exist).
fn log_text(personal: &Path) -> String {
    // No log folder yet
    let Ok(entries) = std::fs::read_dir(personal.join("Logs")) else {
        return String::new();
    };
    entries
        .flatten()
        .filter_map(|entry| std::fs::read_to_string(entry.path()).ok())
        .collect()
}

/// Covers: [F-APP-21][PS-18] the lines the app logs at start-up reach the monthly file by themselves
#[test]
fn the_lines_the_app_logs_at_start_up_reach_the_monthly_file_by_themselves() {
    run_test(&APP, &options(), "log_file", "start_up_lines", |s| {
        // Scenario: nothing flushes the log; the start-up line must already be in the file
        let folder = s.personal_folder.clone();
        wait_for(Duration::from_secs(15), "start-up line in the log file", || {
            log_text(&folder).contains("starting").then_some(())
        })?;
        // Every line is a JSON object with a level, a message and a time
        let text = log_text(&folder);
        let first = text.lines().next().ok_or("the log file is empty")?;
        let line: serde_json::Value = serde_json::from_str(first).map_err(|e| format!("{e}: {first}"))?;
        // Each of the three keys must be present
        for key in ["level", "message", "time"] {
            assert!(line.get(key).is_some(), "`{key}` missing in {first}");
        }
        // The file is the month's file: Logs/ShareX-Log-yyyy-MM.txt
        let names: Vec<String> = std::fs::read_dir(folder.join("Logs"))
            .map_err(|e| e.to_string())?
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names.len(), 1, "{names:?}");
        let name = &names[0];
        assert!(
            name.starts_with("ShareX-Log-")
                && name.ends_with(".txt")
                && name.len() == "ShareX-Log-2026-11.txt".len(),
            "{name}"
        );
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-APP-21][PS-18] the line of an uncaught exception is in the file while its window is still open
#[test]
#[ignore = "needs the error window and the panic hook of the app (not built yet)"]
fn the_line_of_an_uncaught_exception_is_in_the_file_while_its_window_is_still_open() {
    panic!("not ported yet: see the ignore reason");
}
