//! Port of `$TS` `apps/desktop/e2e/cov-c-backup.test.ts` (S-SET-01, F-SET-14, F-SET-15, F-APP-06): the backup dialogs and the
//! personal folder status. All three cases answer a native file or folder dialog, which the app cannot be scripted for yet
//! (R5-13 gap: no dialog fake in the e2e build).
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

/// Covers: [S-SET-01][F-SET-14][F-SET-15] an encrypted export with history imports back: the form asks for the password, offers the history and then asks for a restart
#[test]
#[ignore = "needs a native file dialog answer hook and a password-encrypted export (R5-13 gap): B-19 follow-up"]
fn an_encrypted_export_with_history_imports_back_the_form_asks_for_the_password_offers_the_history_and_then_asks_for_a_restart()
 {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SET-01][F-SET-14][F-SET-15] Restart now relaunches the app and quits it
#[test]
#[ignore = "needs a native file dialog answer hook and a relaunch recorder (R5-13 gap): B-19 follow-up"]
fn restart_now_relaunches_the_app_and_quits_it() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SET-01][F-APP-06] choosing a folder says to restart; choosing the same folder again says it could not be saved
#[test]
#[ignore = "needs a native folder dialog answer hook (R5-13 gap): B-19 follow-up"]
fn choosing_a_folder_says_to_restart_choosing_the_same_folder_again_says_it_could_not_be_saved() {
    panic!("not ported yet: see the ignore reason");
}
