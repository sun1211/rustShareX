//! Port of `$TS` `cov-c-pipeline.test.ts` (plan B-15, card R5-19; S-PIPE-01, S-PIPE-02, F-PIPE-02, F-PIPE-23, FS-14-04): the
//! pipeline windows' lists, preview and effects choice. The after-capture window's tab lists are ported here (the
//! pipeline asks its question since plan B1), and so is the before-upload preview (the destination question is asked, C5, and
//! the mock host is the destination); the effects choice window needs the effects question, which the pipeline does not ask
//! yet: those cases have no test yet and are listed in `E2E-REPORT.md` with their reason.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{trigger_job, wait_for, when_idle};
use sx_e2e_client::pipeline::{close_pipeline_windows, configure_pipeline, start_capture, wait_for_dialog};
use sx_e2e_client::screens::texts_in;
use sx_e2e_client::service_hosts::set_application;
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};
use sx_e2e_client::upload_suites::{Checks, run_upload_case, trigger_hotkey_job, use_mock_uploader};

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

/// The upload cases' app: the one-display screen and the mock host (`SHAREX_E2E_UPLOAD_SERVER`).
static UPLOADS: FileSession = OnceLock::new();

/// Covers: [S-PIPE-02][F-PIPE-23] a picture capture shows the image preview surface with its size badge
/// Ported: $TS cov-c-pipeline.test.ts:54
#[test]
fn a_picture_capture_shows_the_image_preview_surface_with_its_size_badge() {
    run_upload_case(
        &UPLOADS,
        env!("CARGO_BIN_EXE_sharex-desktop"),
        true,
        "cov_c_pipeline",
        "before upload preview",
        |s| {
            // 1. `$TS` `beforeEach`: the mock host is the destination, a fixed capture name, the link is copied after the upload
            when_idle(&mut s.client)?;
            use_mock_uploader(&mut s.client, &s.server)?;
            configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
            set_application(
                &mut s.client,
                &[
                    ("ShowLargeFileSizeWarning", json!(0)),
                    ("ShowMultiUploadWarning", json!(true)),
                    ("DefaultTaskSettings.AfterUploadJob", json!("CopyURLToClipboard")),
                    (
                        "DefaultTaskSettings.AfterCaptureJob",
                        json!("SaveImageToFile, UploadImageToHost, ShowBeforeUploadWindow"),
                    ),
                ],
            )?;
            // 2. The capture stops at the before-upload window
            trigger_hotkey_job(&mut s.client, "PrintScreen")?;
            let tree = wait_for_dialog(&mut s.client, "before-upload", "s-pipe-before-upload")?;
            // 3. The preview surface of the picture (not the no-preview block) and the badge
            let texts = texts_in(&tree);
            let mut checks = Checks::default();
            checks.is(
                "the picture of the preview",
                count_with(&tree, "s-pipe-preview-image") == 1,
                || format!("texts {texts:?}"),
            );
            checks.is(
                "no no-preview block",
                !texts.iter().any(|t| t == "No preview available"),
                || format!("texts {texts:?}"),
            );
            checks.is(
                "the size badge 320 × 200",
                texts.iter().any(|t| t == "320 × 200"),
                || format!("texts {texts:?}"),
            );
            // 4. The question is ended with Esc (`$TS` clicks Cancel, which lies below the window's bottom edge here; that is the
            //    subject of the before-upload cases of `pipeline_dialogs`)
            s.client
                .call("ui.key", json!({ "viewport": "before-upload", "key": "Escape" }))?;
            when_idle(&mut s.client)?;
            checks.finish();
            Ok(())
        },
    )
    .unwrap();
}
