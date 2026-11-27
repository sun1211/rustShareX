//! Port of `$TS` `apps/desktop/e2e/shell-quick-windows.test.ts` (S-SHELL-09..13, F-UI-15, F-UI-16, F-PIPE-01): the
//! actions toolbar, its editor, the drag-and-drop window, the quick task menu and its editor.
//!
//! None of these windows exists yet: the toolbar, its editor and the quick task editor wait for R9-07, the quick task
//! menu for R5-12 and the drop window (S-SHELL-11) for R7-13, so those two cases are BLOCKED. Every case keeps its
//! `$TS` name and stays `#[ignore]`.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

/// Covers: [S-SHELL-09][F-UI-15] a click on a button runs its job; the separator entry draws a divider
#[test]
#[ignore = "the actions toolbar window is not built yet (R9-07)"]
fn c01_c02_a_click_on_a_button_runs_its_job_the_separator_entry_draws_a_divider() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SHELL-09][F-UI-15] the context menu has the lock, stay-on-top, run-at-start-up, edit and close entries
#[test]
#[ignore = "the actions toolbar window is not built yet (R9-07)"]
fn c03_the_context_menu_has_the_lock_stay_on_top_run_at_start_up_edit_and_close_entries() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SHELL-10][F-UI-15] lists one row per entry; Move up and Move down are enabled only where they can act
#[test]
#[ignore = "the actions toolbar editor is not built yet (R9-07)"]
fn o1_c01_lists_one_row_per_entry_move_up_and_move_down_are_enabled_only_where_they_can_act() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SHELL-10][F-UI-15] Move down reorders and saves the list at once; the strip follows
#[test]
#[ignore = "the actions toolbar editor is not built yet (R9-07)"]
fn c02_move_down_reorders_and_saves_the_list_at_once_the_strip_follows() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SHELL-10][F-UI-15] Add offers every job in a menu and inserts the chosen one after the selection; Remove and Delete take rows out
#[test]
#[ignore = "the actions toolbar editor is not built yet (R9-07)"]
fn c03_c04_add_offers_every_job_in_a_menu_and_inserts_the_chosen_one_after_the_selection_remove_and_delete_take_rows_out()
 {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SHELL-10][F-UI-15] Close closes the editor window
#[test]
#[ignore = "the actions toolbar editor is not built yet (R9-07)"]
fn c05_close_closes_the_editor_window() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SHELL-11][F-UI-16] text dropped on the window is uploaded as text
#[test]
#[ignore = "BLOCKED: waits for R7-13 (drop window)"]
fn c01_text_dropped_on_the_window_is_uploaded_as_text() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SHELL-11][F-UI-16] an empty drop uploads nothing
#[test]
#[ignore = "BLOCKED: waits for R7-13 (drop window)"]
fn c02_an_empty_drop_uploads_nothing() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SHELL-12][F-PIPE-01] lists the presets as buttons plus Continue and Cancel; Continue keeps the configured flags
#[test]
#[ignore = "the quick task menu is not built yet (R5-12)"]
fn o1_c01_c02_lists_the_presets_as_buttons_plus_continue_and_cancel_continue_keeps_the_configured_flags() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SHELL-13][F-PIPE-01] lists the quick tasks; Reset asks first and Cancel keeps the list
#[test]
#[ignore = "the quick task menu editor is not built yet (R9-07)"]
fn o1_c01_c06_lists_the_quick_tasks_reset_asks_first_and_cancel_keeps_the_list() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SHELL-13][F-PIPE-01] Add creates a named item, Move reorders, Remove deletes, Reset restores the defaults
#[test]
#[ignore = "the quick task menu editor is not built yet (R9-07)"]
fn c02_c03_c04_c05_c06_add_creates_a_named_item_move_reorders_remove_deletes_reset_restores_the_defaults() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SHELL-13][F-PIPE-01] the item dialog's Cancel adds nothing
#[test]
#[ignore = "the quick task menu editor is not built yet (R9-07)"]
fn c07_the_item_dialog_s_cancel_adds_nothing() {
    panic!("not ported yet: see the ignore reason");
}
