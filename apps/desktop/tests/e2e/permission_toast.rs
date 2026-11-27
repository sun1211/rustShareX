//! Port of `$TS` `apps/desktop/e2e/permission-toast.test.ts` (S-NEW-02, S-SHELL-08, F-CAP-02): the "Permission needed" message
//! of a screenshot without Screen Recording (macOS). The toast of a failed capture and its click action belong to B-30.
#![cfg(all(feature = "e2e", target_os = "macos"))]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

/// Covers: [S-NEW-02][S-SHELL-08][F-CAP-02] a screenshot without Screen Recording says what is missing; clicking the message opens the Checklist and closes the toast
#[test]
#[ignore = "needs the toast tree and click action of a failed capture: B-30"]
fn a_screenshot_without_screen_recording_says_what_is_missing_clicking_the_message_opens_the_checklist_and_closes_the_toast()
 {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-NEW-02][S-SHELL-08][F-CAP-02] Application settings that are open on another page come back on the Checklist
#[test]
#[ignore = "needs the toast click action of a failed capture: B-30"]
fn application_settings_that_are_open_on_another_page_come_back_on_the_checklist() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-NEW-02][S-SHELL-08][F-CAP-02] a screenshot with Screen Recording granted shows no such message
#[test]
#[ignore = "needs the toast tree of the capture result: B-30"]
fn a_screenshot_with_screen_recording_granted_shows_no_such_message() {
    panic!("not ported yet: see the ignore reason");
}
