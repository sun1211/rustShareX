//! Port of `$TS` `apps/desktop/e2e/cov-c-onboarding.test.ts` (S-NEW-01, S-NEW-02, F-UI-18): the onboarding window and the
//! checklist detail (macOS). The app does not open the onboarding at start-up yet (R5-15 gap: `permissions.request_missing`
//! is not called at start), so the onboarding cases wait for that wiring.
#![cfg(all(feature = "e2e", target_os = "macos"))]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

/// Covers: [S-NEW-01][F-UI-18] Skip closes the window and writes the marker like Continue
#[test]
#[ignore = "needs the onboarding opened at start-up while a permission is missing (R5-15 gap): B-19 follow-up"]
fn skip_closes_the_window_and_writes_the_marker_like_continue() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-NEW-01][F-UI-18] granting Screen Recording while it is open offers a restart; Restart relaunches and quits the app
#[test]
#[ignore = "needs a permission fake that changes while the app runs and the start-up onboarding: B-19 follow-up"]
fn granting_screen_recording_while_it_is_open_offers_a_restart_restart_relaunches_and_quits_the_app() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-NEW-01][F-UI-18] opening the running app again (Dock icon) brings the onboarding back while Screen Recording is denied, and not once it is granted
#[test]
#[ignore = "needs the reopen event of the Dock icon and the start-up onboarding: B-19 follow-up"]
fn opening_the_running_app_again_dock_icon_brings_the_onboarding_back_while_screen_recording_is_denied_and_not_once_it_is_granted()
 {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-NEW-01][F-UI-18] a second launch without arguments opens the onboarding again while a permission is missing; one that runs a job does not
#[test]
#[ignore = "needs the second-launch path to open the onboarding: B-19 follow-up"]
fn a_second_launch_without_arguments_opens_the_onboarding_again_while_a_permission_is_missing_one_that_runs_a_job_does_not()
 {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-NEW-02][F-UI-18] the FFmpeg row names the program that was found
#[test]
#[ignore = "needs an FFmpeg fixture the Checklist page can find (`SHAREX_E2E_FFMPEG`): B-36"]
fn the_ffmpeg_row_names_the_program_that_was_found() {
    panic!("not ported yet: see the ignore reason");
}
