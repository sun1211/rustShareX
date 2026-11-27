//! Port of `$TS` `apps/desktop/e2e/visual-pipeline.test.ts` (D20, S-PIPE-01..06, S-UPL-01..04): baselines of the
//! pipeline windows (plan B-15, card R5-19).
//!
//! The file-exists window opens end to end, but a screenshot of a child viewport does not come back yet. The other
//! windows are not asked by the pipeline yet (B-14 follow-up) or need the mock host (B-33). Every case keeps its `$TS`
//! name as an `#[ignore]`d case naming the owner, so no baseline exists yet.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

/// Covers: [D20][S-PIPE-01] after-capture window
#[test]
#[ignore = "the pipeline does not ask the after-capture question yet: B-14 follow-up"]
fn s_pipe_01_after_capture_window() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [D20][S-PIPE-02] before-upload window
#[test]
#[ignore = "the pipeline does not ask the before-upload question yet and needs uploads: B-14 follow-up, B-33"]
fn s_pipe_02_before_upload_window() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [D20][S-PIPE-03] after-upload window
#[test]
#[ignore = "needs a finished upload: B-33 (mock host)"]
fn s_pipe_03_after_upload_window() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [D20][S-PIPE-04] file exists window
#[test]
#[ignore = "`ui.screenshot` of a child viewport times out (the read-back never arrives for the dialog window): B-30 (windows follow-up) must make dialog windows capturable"]
fn s_pipe_04_file_exists_window() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [D20][S-PIPE-05] large file warning
#[test]
#[ignore = "the pipeline does not ask the large-file question yet: B-14 follow-up"]
fn s_pipe_05_large_file_warning() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [D20][S-PIPE-06] multi-file upload confirmation
#[test]
#[ignore = "the pipeline does not ask the multi-file question yet and needs uploads: B-14 follow-up, B-33"]
fn s_pipe_06_multi_file_upload_confirmation() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [D20][S-UPL-03] shorten URL window
#[test]
#[ignore = "the upload windows are not built yet: B-30 (windows follow-up) and B-33"]
fn s_upl_03_shorten_url_window() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [D20][S-UPL-01] clipboard upload window
#[test]
#[ignore = "the upload windows are not built yet: B-30 (windows follow-up) and B-33"]
fn s_upl_01_clipboard_upload_window() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [D20][S-UPL-02] URL upload window
#[test]
#[ignore = "the upload windows are not built yet: B-30 (windows follow-up) and B-33"]
fn s_upl_02_url_upload_window() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [D20][S-UPL-04] text upload window
#[test]
#[ignore = "the upload windows are not built yet: B-30 (windows follow-up) and B-33"]
fn s_upl_04_text_upload_window() {
    panic!("not ported yet: see the ignore reason");
}
