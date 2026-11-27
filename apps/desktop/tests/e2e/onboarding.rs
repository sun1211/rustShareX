//! Port of `$TS` `apps/desktop/e2e/onboarding.test.ts` (S-NEW-01, S-NEW-02): the permission onboarding (macOS). The app does
//! not open the onboarding at start-up yet (R5-15 gap: `permissions.request_missing` is not called at start).
#![cfg(all(feature = "e2e", target_os = "macos"))]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

/// Covers: [S-NEW-01][S-NEW-02] first run shows the onboarding with the denied permission; Continue closes it and writes the marker
#[test]
#[ignore = "needs the onboarding opened at start-up while a permission is missing (R5-15 gap): B-19 follow-up"]
fn first_run_shows_the_onboarding_with_the_denied_permission_continue_closes_it_and_writes_the_marker() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-NEW-01][S-NEW-02] a permission that was ignored brings the onboarding back at the next start, until it is granted
#[test]
#[ignore = "needs the onboarding opened at start-up while a permission is missing (R5-15 gap): B-19 follow-up"]
fn a_permission_that_was_ignored_brings_the_onboarding_back_at_the_next_start_until_it_is_granted() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-NEW-01][S-NEW-02] the Checklist page of the application settings lists permissions and hotkeys
#[test]
#[ignore = "needs the Checklist page reached by id from the Application settings window: B-19 follow-up"]
fn the_checklist_page_of_the_application_settings_lists_permissions_and_hotkeys() {
    panic!("not ported yet: see the ignore reason");
}
