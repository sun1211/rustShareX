//! Port of `$TS` `apps/desktop/e2e/interaction-dialogs.test.ts` (F-PIPE-01, F-PIPE-02, F-PIPE-29): the quick task menu, the
//! after-capture window and the file exists dialog. The pipeline asks only the file-exists question today (B-14), and that
//! case is ported in `pipeline_dialogs.rs`; the other three wait for their questions.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

/// Covers: [F-PIPE-01][FS-06-02] a preset replaces the flags for this run: 'Save' writes the file; Cancel writes nothing
#[test]
#[ignore = "the pipeline does not ask the quick task question yet: B-14 follow-up"]
fn a_preset_replaces_the_flags_for_this_run_save_writes_the_file_cancel_writes_nothing() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-PIPE-02][FS-06-02] Continue with a new file name saves under that name; Cancel saves nothing
#[test]
#[ignore = "the pipeline does not ask the after-capture question yet: B-14 follow-up"]
fn continue_with_a_new_file_name_saves_under_that_name_cancel_saves_nothing() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-PIPE-02][FS-06-02] Copy puts the image on the clipboard only: no file
#[test]
#[ignore = "the pipeline does not ask the after-capture question yet: B-14 follow-up"]
fn copy_puts_the_image_on_the_clipboard_only_no_file() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-PIPE-29][FS-06-05] overwrite keeps one file, unique name makes a second, a new name uses it, cancel skips the save
#[test]
#[ignore = "ported and run in pipeline_dialogs.rs (the file-exists dialog); not repeated here"]
fn overwrite_keeps_one_file_unique_name_makes_a_second_a_new_name_uses_it_cancel_skips_the_save() {
    panic!("not ported yet: see the ignore reason");
}
