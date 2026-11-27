//! Port of `$TS` `apps/desktop/e2e/import-wizard.test.ts` (S-NEW-03, S-NEW-04, F-SET-20, FS-02-12, FS-10-10): the import wizard
//! of an existing ShareX folder. Every case picks a folder or a file through a native dialog, which the e2e build cannot
//! answer yet (R5-13 gap).
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

/// Covers: [S-NEW-03][F-SET-20] lists the steps, explains a folder without settings and an unreadable one, and enables Next only for a ShareX folder
#[test]
#[ignore = "needs a native folder dialog answer hook (R5-13 gap): B-19 follow-up"]
fn lists_the_steps_explains_a_folder_without_settings_and_an_unreadable_one_and_enables_next_only_for_a_sharex_folder()
 {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-NEW-03][F-SET-20] 'Import a .sxb backup…' hands over to the backup import dialog
#[test]
#[ignore = "needs the wizard opened by id from the Settings page and a native dialog hook (R5-13 gap): B-19 follow-up"]
fn import_a_sxb_backup_hands_over_to_the_backup_import_dialog() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-NEW-03][S-NEW-04][F-SET-20][FS-02-12][FS-10-10] imports the ticked items with progress; the report lists them and the accounts to reconnect; Reconnect opens the page
#[test]
#[ignore = "needs a native folder dialog answer hook (R5-13 gap): B-19 follow-up"]
fn imports_the_ticked_items_with_progress_the_report_lists_them_and_the_accounts_to_reconnect_reconnect_opens_the_page()
 {
    panic!("not ported yet: see the ignore reason");
}
