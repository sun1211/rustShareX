//! Port of `$TS` `cov-c-pipeline.test.ts` (plan B-15, card R5-19): the pipeline windows' lists, preview and effects
//! choice. None of the windows is asked by the pipeline yet, so every case is `#[ignore]`d with its owner.
#![cfg(feature = "e2e")]
#![allow(clippy::panic)]

/// Covers: [S-PIPE-01][F-PIPE-02] the capture tab lists the capture flags and the upload tab lists the upload flags, each with its own list
#[test]
#[ignore = "the pipeline does not ask the after-capture question yet: B-14 follow-up"]
fn the_capture_tab_lists_the_capture_flags_and_the_upload_tab_lists_the_upload_flags() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-PIPE-02][F-PIPE-23] a picture capture shows the image preview surface with its size badge
#[test]
#[ignore = "the pipeline does not ask the before-upload question yet and needs uploads: B-14 follow-up, B-33"]
fn a_picture_capture_shows_the_image_preview_surface_with_its_size_badge() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-PIPE-01][FS-14-04] lists the presets and Cancel answers the window and the task ends
#[test]
#[ignore = "the image effects choice window is not asked by the pipeline yet: B-14 follow-up (effects: B-24)"]
fn lists_the_presets_and_cancel_answers_the_window_and_the_task_ends() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-PIPE-01][FS-14-04] without presets the window says so
#[test]
#[ignore = "the image effects choice window is not asked by the pipeline yet: B-14 follow-up (effects: B-24)"]
fn without_presets_the_window_says_so() {
    panic!("not ported yet: see the ignore reason");
}
