//! The toast window and the pipeline dialogs of R5-12 (S-SHELL-08, S-SHELL-12, S-PIPE-01/02/04/05/06) in the running
//! app, driven through the control channel.
//!
//! A toast is opened by the `notifications.show` command and drawn in its own viewport. The dialogs open only while a
//! task waits for their question: a capture of the fake display whose flags name `ShowQuickTaskMenu` makes the pipeline
//! ask (plan B1). The dialogs' answers are also covered by the unit tests in `features/domain/tasks/tests/ui_ported.rs`.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{trigger_job, wait_for, when_idle};
use sx_e2e_client::pipeline::{
    close_pipeline_windows, configure_pipeline, saved_names, start_capture, wait_for_dialog,
};
use sx_e2e_client::session::{FileSession, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

static CAPTURE_APP: FileSession = OnceLock::new();

/// The app with the one-display fixture as its screen.
fn capture_options() -> SessionOptions {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/display-layouts/single")
        .canonicalize()
        .expect("the fixture folder exists");
    SessionOptions {
        env: vec![(
            "SHAREX_E2E_FAKE_CAPTURE".to_owned(),
            fixture.to_string_lossy().into_owned(),
        )],
        ..options()
    }
}

/// The app launch of this file.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// Covers: [F-TASK-10][S-SHELL-08][S-COM-10] a notification opens the toast window, which draws no frame while it only waits
/// (plan v6 card C2 (3)) and lets the app settle again when it closes
#[test]
fn a_notification_opens_the_toast_window_which_waits_without_frames_until_it_closes() {
    run_test(&APP, &options(), "pipeline_windows", "toast", |s| {
        when_idle(&mut s.client)?;
        // 1. Nothing is shown before a notification
        // 2. The command shows a toast
        let shown = trigger_job(
            &mut s.client,
            "notifications.show",
            json!({ "context": { "title": "ShareX - Task completed", "text": "https://example.test/a.png" } }),
        )?;
        assert_eq!(shown["shown"], true, "{shown}");
        // 3. The open toast window waits for its fade with no frame, so the app settles (a toast's own tree is
        //    not inspectable yet: the bridge records one tree for every immediate viewport)
        std::thread::sleep(Duration::from_millis(300));
        assert!(
            s.client.settle(Duration::from_millis(500)).is_ok(),
            "a toast that only waits kept the app drawing"
        );
        // 4. Closing the toast lets the app settle again
        trigger_job(&mut s.client, "notifications.close_active", json!({ "autoHide": true }))?;
        std::thread::sleep(Duration::from_millis(800));
        when_idle(&mut s.client)?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SHELL-12][F-PIPE-01][S-PIPE-01][S-PIPE-04] with no task waiting for an answer no dialog is open and the app is idle
#[test]
fn no_pipeline_dialog_is_open_while_no_task_waits() {
    run_test(&APP, &options(), "pipeline_windows", "idle", |s| {
        // The dialogs open from the queue's questions only: an idle app has none, so nothing repaints
        when_idle(&mut s.client)?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SHELL-12][F-PIPE-01][FS-06-09] a waiting quick task question opens the menu and Continue answers it
#[test]
fn a_waiting_quick_task_question_opens_the_menu_and_continue_answers_it() {
    run_test(
        &CAPTURE_APP,
        &capture_options(),
        "pipeline_windows",
        "quick task",
        |s| {
            // 1. A capture whose flags name the menu waits for the answer: the menu opens with Continue and the presets
            close_pipeline_windows(&mut s.client)?;
            configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
            start_capture(&mut s.client, "ShowQuickTaskMenu, SaveImageToFile")?;
            let tree = wait_for_dialog(&mut s.client, "quick-task-menu", "s-pipe-quick-continue")?;
            let ids = sx_e2e_client::screens::test_ids_in(&tree);
            assert!(ids.iter().any(|i| i == "s-pipe-quick-preset-0"), "{ids:?}");
            assert!(ids.iter().any(|i| i == "s-pipe-quick-cancel"), "{ids:?}");
            // 2. Nothing ran while the menu was open
            assert!(saved_names(&s.personal_folder).is_empty());
            // 3. Continue answers it: the configured flags run and the menu closes
            s.client.call(
                "ui.clickId",
                json!({ "viewport": "quick-task-menu", "id": "s-pipe-quick-continue" }),
            )?;
            when_idle(&mut s.client)?;
            let folder = s.personal_folder.clone();
            wait_for(Duration::from_secs(15), "the saved file", || {
                (!saved_names(&folder).is_empty()).then_some(())
            })?;
            assert_eq!(saved_names(&s.personal_folder), ["shot.png"]);
            Ok(())
        },
    )
    .unwrap();
}
