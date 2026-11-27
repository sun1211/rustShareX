//! Port of `$TS` `apps/desktop/e2e/cov-d-empty-states.test.ts` (F-SHELL-01, S-NEW-06): placeholder windows.
//!
//! These cases open each window kind with no request and read its empty placeholder. The channel cannot open a
//! window of a given kind yet and only the main window is registered (dialogs, toast, response, after-upload and pin
//! windows: R5-12; the region overlay: R5-11), so each case keeps its `$TS` name and stays `#[ignore]`.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

/// Covers: [F-SHELL-01][S-NEW-06] a known kind without a registered screen renders the window-missing notice carrying the kind
#[test]
#[ignore = "needs an open_window control method for a kind without content (R5-07 follow-up)"]
fn a_known_kind_without_a_registered_screen_renders_the_window_missing_notice_carrying_the_kind() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-SHELL-01][S-NEW-06] the theme root wraps every window
#[test]
#[ignore = "needs an open_window control method and a second inspectable viewport (R5-07 follow-up)"]
fn the_theme_root_wraps_every_window() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-SHELL-01][S-NEW-06] a dialog window without a request is an empty placeholder
#[test]
#[ignore = "the dialog window is not built yet (R5-12)"]
fn a_dialog_window_without_a_request_is_an_empty_placeholder() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-SHELL-01][S-NEW-06] a toast window without a toast is an empty placeholder
#[test]
#[ignore = "the toast window is not built yet (R5-12)"]
fn a_toast_window_without_a_toast_is_an_empty_placeholder() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-SHELL-01][S-NEW-06] a response window without a stored response is empty
#[test]
#[ignore = "the response window is not built yet (upload windows, R7-13)"]
fn a_response_window_without_a_stored_response_is_empty() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-SHELL-01][S-NEW-06] an after-upload window without a session is empty
#[test]
#[ignore = "the after-upload window is not built yet (R5-12)"]
fn an_after_upload_window_without_a_session_is_empty() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-SHELL-01][S-NEW-06] a pin window without an image shows the loading frame
#[test]
#[ignore = "the pin window is not built yet (R5-12)"]
fn a_pin_window_without_an_image_shows_the_loading_frame() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-SHELL-01][S-NEW-06] the toast page hosts the sound player as a silent element (there is no sound window any more)
#[test]
#[ignore = "the toast window and its sound player are not built yet (R5-12)"]
fn the_toast_page_hosts_the_sound_player_as_a_silent_element_there_is_no_sound_window_any_more() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-SHELL-01][S-NEW-06] an idle region overlay page is the empty placeholder
#[test]
#[ignore = "the region overlay is not built yet (R5-11)"]
fn an_idle_region_overlay_page_is_the_empty_placeholder() {
    panic!("not ported yet: see the ignore reason");
}
