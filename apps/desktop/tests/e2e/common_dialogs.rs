//! Port of `$TS` `apps/desktop/e2e/common-dialogs.test.ts` (F-UI-20): the error window for an unhandled exception.
//! Opening an error prompt from a test needs a control hook the app does not have yet.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

/// Covers: [F-UI-20] shows the message and details with Open log file, Continue and Quit; Continue and Open log file keep the app
#[test]
#[ignore = "needs a control hook that opens a prompt with a payload (`ui.askPrompt`): B-19 follow-up"]
fn shows_the_message_and_details_with_open_log_file_continue_and_quit_continue_and_open_log_file_keep_the_app()
 {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-UI-20] Quit closes ShareX
#[test]
#[ignore = "needs a control hook that opens a prompt with a payload (`ui.askPrompt`): B-19 follow-up"]
fn quit_closes_sharex() {
    panic!("not ported yet: see the ignore reason");
}
