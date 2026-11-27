//! The toast window and the pipeline dialogs of R5-12 (S-SHELL-08, S-SHELL-12, S-PIPE-01/02/04/05/06) in the running
//! app, driven through the control channel.
//!
//! A toast is opened by the `notifications.show` command and drawn in its own viewport. The dialogs open only while a
//! task waits for their question; the capture pipeline cannot be fed pixels over the channel yet (display fake: R5-13),
//! so the one case that needs a waiting task is `#[ignore]` with that reason. The dialogs' answers are covered by the
//! unit tests in `features/domain/tasks/tests/ui_ported.rs`.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{trigger_job, when_idle};
use sx_e2e_client::session::{FileSession, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

/// The app launch of this file.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// Covers: [F-TASK-10][S-SHELL-08][S-COM-10] a notification opens the toast window, which keeps the app repainting until it closes
#[test]
fn a_notification_opens_the_toast_window_which_repaints_until_it_closes() {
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
        // 3. The open toast window counts down frame by frame, so the app does not settle (a toast's own tree is
        //    not inspectable yet: the bridge records one tree for every immediate viewport)
        std::thread::sleep(Duration::from_millis(300));
        assert!(
            s.client.settle(Duration::from_millis(500)).is_err(),
            "the app settled while a toast was on screen"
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

/// Covers: [S-SHELL-08] the toast window shows the title and the text of the notification
#[test]
#[ignore = "the bridge records one tree for all immediate viewports, so a toast's own widgets cannot be inspected yet"]
fn the_toast_window_shows_the_title_and_the_text_of_the_notification() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SHELL-12][F-PIPE-01][FS-06-09] a waiting quick task question opens the menu; Continue answers it
#[test]
#[ignore = "needs a task that waits for the quick task menu: the pipeline does not ask it yet and the display fake is R5-13"]
fn a_waiting_quick_task_question_opens_the_menu_and_continue_answers_it() {
    panic!("not ported yet: see the ignore reason");
}
