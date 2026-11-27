//! Port of `$TS` `apps/desktop/e2e/checklist-page.test.ts` (S-NEW-02, S-SET-01, F-NEW-02): the Checklist settings page (macOS).
//! Both cases wait for pieces the page does not expose to the control channel yet.
#![cfg(all(feature = "e2e", target_os = "macos"))]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

/// Covers: [S-NEW-02][S-SET-01][F-NEW-02] the Refresh button in the card heading reads the permissions again and spins while it does
#[test]
#[ignore = "needs a permission fake that changes while the app runs (`platform.fake.permissions.set`): B-19 follow-up"]
fn the_refresh_button_in_the_card_heading_reads_the_permissions_again_and_spins_while_it_does() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-NEW-02][S-SET-01][F-NEW-02] clicking the Microphone or Camera row, which have no button, opens its System Settings pane
#[test]
#[ignore = "needs the Microphone and Camera rows reached by id on the Checklist page: B-19 follow-up"]
fn clicking_the_microphone_or_camera_row_which_have_no_button_opens_its_system_settings_pane() {
    panic!("not ported yet: see the ignore reason");
}
