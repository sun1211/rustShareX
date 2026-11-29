//! Port of `$TS` `cov-c-pipeline.test.ts` (plan B-15, card R5-19; S-PIPE-01, S-PIPE-02, F-PIPE-02, F-PIPE-23, FS-14-04): the
//! pipeline windows' lists, preview and effects choice. The after-capture window's tab lists are ported here (the
//! pipeline asks its question since plan B1); the before-upload preview needs the before-upload question and the
//! effects choice window needs the effects question, which the pipeline does not ask yet: those cases have no test yet
//! and are listed in `E2E-REPORT.md` with their reason.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{trigger_job, wait_for, when_idle};
use sx_e2e_client::pipeline::{close_pipeline_windows, configure_pipeline, start_capture, wait_for_dialog};
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

/// A display-layout fixture folder of the repository.
fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/display-layouts")
        .join(name)
        .canonicalize()
        .expect("the fixture folder exists")
}

/// The app with the one-display fixture as its screen.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        env: vec![(
            "SHAREX_E2E_FAKE_CAPTURE".to_owned(),
            fixture("single").to_string_lossy().into_owned(),
        )],
        ..SessionOptions::default()
    }
}

/// How many nodes of the window's tree have an id that starts with `prefix`.
fn count_with(tree: &Value, prefix: &str) -> usize {
    tree["nodes"].as_array().map_or(0, |nodes| {
        nodes
            .iter()
            .filter(|n| n["id"].as_str().is_some_and(|i| i.starts_with(prefix)))
            .count()
    })
}

/// Waits (5 s) until the after-capture window's tree holds `holds`, and returns it.
fn wait_tree(s: &mut Session, what: &str, holds: impl Fn(&Value) -> bool) -> Result<Value, String> {
    wait_for(Duration::from_secs(5), what, || {
        s.client.inspect("after-capture").ok().filter(|t| holds(t))
    })
}

/// Covers: [S-PIPE-01][F-PIPE-02] the capture tab lists the capture flags and the upload tab lists the upload flags, each with its own list
#[test]
fn the_capture_tab_lists_the_capture_flags_and_the_upload_tab_lists_the_upload_flags() {
    run_test(&APP, &options(), "cov_c_pipeline", "after capture lists", |s| {
        // The settings: CopyURLToClipboard after an upload, the window and Save after the capture
        close_pipeline_windows(&mut s.client)?;
        configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
        trigger_job(
            &mut s.client,
            "tasks.configure_upload",
            json!({ "afterUpload": 8 }),
        )?;
        start_capture(&mut s.client, "ShowAfterCaptureWindow, SaveImageToFile")?;
        // 1. The capture tab is the first one: its list holds the capture flag boxes, the upload list is not drawn
        let tree = wait_for_dialog(&mut s.client, "after-capture", "s-pipe-after-continue")?;
        assert!(count_with(&tree, "s-pipe-after-flag-") > 3, "{tree}");
        assert_eq!(count_with(&tree, "s-pipe-after-upload-"), 0);
        // 2. The upload tab swaps to the upload list with the upload flag boxes
        s.client.call(
            "ui.clickId",
            json!({ "viewport": "after-capture", "id": "s-pipe-after-tab-upload" }),
        )?;
        let tree = wait_tree(s, "the upload list", |t| {
            count_with(t, "s-pipe-after-upload-") > 2
        })?;
        assert_eq!(count_with(&tree, "s-pipe-after-flag-"), 0);
        s.client.call(
            "ui.clickId",
            json!({ "viewport": "after-capture", "id": "s-pipe-after-cancel" }),
        )?;
        when_idle(&mut s.client)?;
        Ok(())
    })
    .unwrap();
}
