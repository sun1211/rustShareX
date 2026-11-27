//! Port of `$TS` `apps/desktop/e2e/w3-mac-permissions.test.ts` (MAC-21, S-NEW-01, S-NEW-02, F-UI-18): macOS permission states and
//! System Settings links (macOS). The start-up does not open the onboarding or a System Settings pane yet (R5-15 gap).
#![cfg(all(feature = "e2e", target_os = "macos"))]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

/// Covers: [S-NEW-01][S-NEW-02][F-UI-18] a never-asked permission shows as not granted, the start opens the Screen Recording pane, and each Open System Settings button opens its pane
#[test]
#[ignore = "needs the start-up onboarding and the pane opened at start (R5-15 gap): B-19 follow-up"]
fn a_never_asked_permission_shows_as_not_granted_the_start_opens_the_screen_recording_pane_and_each_open_system_settings_button_opens_its_pane()
 {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-NEW-01][S-NEW-02][F-UI-18] the Checklist settings page opens the same panes
#[test]
#[ignore = "needs the Checklist page reached by id from the Application settings window: B-19 follow-up"]
fn the_checklist_settings_page_opens_the_same_panes() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-NEW-01][S-NEW-02][F-UI-18] a granted Screen Recording permission opens no pane at the start, even while Accessibility is missing
#[test]
#[ignore = "needs the start-up onboarding (R5-15 gap): B-19 follow-up"]
fn a_granted_screen_recording_permission_opens_no_pane_at_the_start_even_while_accessibility_is_missing() {
    panic!("not ported yet: see the ignore reason");
}
