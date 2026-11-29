//! Port of `$TS` `apps/desktop/e2e/shell-toolbar-drop.test.ts` (F-UI-15, F-UI-16, F-APP-13, FS-19-05, FS-19-06): the
//! actions toolbar, the drag-and-drop window and the toolbar at start-up.
//!
//! The toolbar windows wait for R9-07 and the drop window for R7-13 (BLOCKED); every case keeps its `$TS` name and
//! stays `#[ignore]`.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

/// Covers: [F-UI-15][FS-19-05] shows one button per job and a separator; the right-click menu locks, keeps on top and sets the startup option
#[test]
#[ignore = "the actions toolbar window is built (R9-07, kittest-verified) but this case is not ported to the channel yet"]
fn shows_one_button_per_job_and_a_separator_the_right_click_menu_locks_keeps_on_top_and_sets_the_startup_option()
 {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-UI-15][FS-19-05] remembers the position after a move unless the position is locked; the editor shows the job list
#[test]
#[ignore = "the actions toolbar window and its editor is built (R9-07, kittest-verified) but this case is not ported to the channel yet"]
fn remembers_the_position_after_a_move_unless_the_position_is_locked_the_editor_shows_the_job_list() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-UI-16][FS-19-06] is placed by DropSize, DropOffset and DropAlignment, uses DropOpacity and closes with Escape
#[test]
#[ignore = "BLOCKED: waits for R7-13 (drop window)"]
fn is_placed_by_dropsize_dropoffset_and_dropalignment_uses_dropopacity_and_closes_with_escape() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-APP-13] opens the strip when ActionsToolbarRunAtStartup is on and stays closed when it is off
#[test]
#[ignore = "the actions toolbar window is built (R9-07, kittest-verified) but this case is not ported to the channel yet"]
fn opens_the_strip_when_actionstoolbarrunatstartup_is_on_and_stays_closed_when_it_is_off() {
    panic!("not ported yet: see the ignore reason");
}
