//! Port of `$TS` `apps/desktop/e2e/cov-c-toolbar.test.ts` (S-SHELL-09, S-SHELL-10, S-SHELL-13, F-UI-15, F-PIPE-01).
//!
//! The actions toolbar, its editor and the quick task editor are separate windows that no card has built yet; the
//! three cases keep their `$TS` names and stay `#[ignore]` until R9-07 (S-SHELL-09/10/13) lands.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

/// Covers: [S-SHELL-09][F-UI-15] shows 'Drop to upload' while something is dragged over the strip and hides it when the drag leaves
#[test]
#[ignore = "the actions toolbar window is built (R9-07, kittest-verified) but this case is not ported to the channel yet and the channel cannot start an OS drag"]
fn shows_drop_to_upload_while_something_is_dragged_over_the_strip_and_hides_it_when_the_drag_leaves() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SHELL-10][F-UI-15] lists one row per job of the toolbar in a list
#[test]
#[ignore = "the actions toolbar editor is built (R9-07, kittest-verified) but this case is not ported to the channel yet"]
fn lists_one_row_per_job_of_the_toolbar_in_a_list() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SHELL-13][F-PIPE-01] the list shows the quick tasks, the dialog offers the upload tasks and Close closes the window
#[test]
#[ignore = "the quick task editor is built (R9-07, kittest-verified) but this case is not ported to the channel yet"]
fn the_list_shows_the_quick_tasks_the_dialog_offers_the_upload_tasks_and_close_closes_the_window() {
    panic!("not ported yet: see the ignore reason");
}
