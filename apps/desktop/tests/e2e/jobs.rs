//! Job catalog guard (plan B-20, card R5-17; `$TS` `jobs.test.ts`): the built app must not refuse a job the platform can
//! run. The capability table is read from the running app itself (`jobs.unsupported`), so a table that never reached
//! the jobs feature, or a missing capability declaration, shows up here instead of as a silently dead hotkey.
//!
//! `jobs_status_reports_every_job_handled_and_none_pending` is Rust-only: it proves the five jobs that had no handler
//! (plan gap G4) are handled in the running app.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{trigger_job, wait_for};
use sx_e2e_client::session::{FileSession, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

/// The app launch of this file.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// Covers: [FS-04-01][FS-04-02][FS-04-03] every capture, upload, recording and tool job passes the capability check of this OS
#[test]
fn every_capture_upload_recording_and_tool_job_passes_the_capability_check_of_this_os() {
    run_test(&APP, &options(), "jobs", "capability_check", |s| {
        // 1. Wait until the app is ready: its tray menu has rows
        wait_for(Duration::from_secs(20), "app ready", || {
            let menu = s.client.call("tray.menu", json!({})).ok()?;
            menu["items"]
                .as_array()
                .is_some_and(|rows| !rows.is_empty())
                .then_some(())
        })?;
        // 2. Read every refused job from the running app
        let reply = trigger_job(&mut s.client, "jobs.unsupported", json!(null))?;
        // The table must have reached the jobs feature: with no table nothing is refused, which would pass for the wrong reason
        assert_eq!(
            reply["configured"], true,
            "the jobs feature never got a capability table: {reply}"
        );
        let refused: Vec<(String, String)> = reply["unsupported"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|e| {
                (
                    e["job"].as_str().unwrap_or_default().to_owned(),
                    e["feature"].as_str().unwrap_or_default().to_owned(),
                )
            })
            .collect();
        // 3. macOS runs every catalog job (the original's Windows-only jobs have macOS equivalents or are not in the catalog)
        if cfg!(target_os = "macos") {
            assert!(refused.is_empty(), "refused on macOS: {refused:?}");
        } else {
            // The other systems may refuse some jobs, but never these four
            let wrongly: Vec<_> = refused
                .iter()
                .filter(|(job, _)| {
                    ["PrintScreen", "FileUpload", "ClipboardUpload", "ShortenURL"].contains(&job.as_str())
                })
                .collect();
            assert!(wrongly.is_empty(), "refused: {wrongly:?}");
        }
        Ok(())
    })
    .unwrap();
}

/// Covers: [FS-04-01] Rust-only: every one of the 81 jobs has a handler in the running app and none waits for a later card
#[test]
fn jobs_status_reports_every_job_handled_and_none_pending() {
    run_test(&APP, &options(), "jobs", "status", |s| {
        let status = trigger_job(&mut s.client, "jobs.status", json!(null))?;
        // 1. No job is planned for a later card: the start-up marked none
        assert_eq!(status["notYetPorted"], json!([]), "{status}");
        // 2. No job is a wiring gap either
        assert_eq!(status["unhandled"], json!([]), "{status}");
        // 3. All 81 jobs (the 82 members of the enum without `None`) have a handler
        assert_eq!(status["handled"], json!(81), "{status}");
        // 4. The five that had none are among them: asking for each reaches a handler, never `job.not-handled`
        // (DisableHotkeys twice, so the hotkeys are back on for whatever test runs next)
        for job in [
            "VideoConverter",
            "VideoTrimmer",
            "VideoThumbnailer",
            "AnimatedGifTrimmer",
            "DisableHotkeys",
            "DisableHotkeys",
        ] {
            let out = trigger_job(&mut s.client, "jobs.run", json!({ "job": job }))?;
            assert_eq!(out["status"], "dispatched", "{job}: {out}");
        }
        Ok(())
    })
    .unwrap();
}
