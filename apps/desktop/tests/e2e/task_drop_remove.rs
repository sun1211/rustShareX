//! Port of `$TS` `task-drop-remove.test.ts` (plan B-15, card R5-19): drop on the main window, removing a task and the
//! task states. Drops need the OS file-drop hook (R7-13) and the states need uploads (B-33), so every case is
//! `#[ignore]`d with its owner.
#![cfg(feature = "e2e")]
#![allow(clippy::panic)]

/// Covers: [F-UP-19] dropped text uploads as text and a dropped picture goes through the image pipeline
#[test]
#[ignore = "the OS drop cannot be driven over the control channel yet: R7-13; uploads: B-33"]
fn dropped_text_uploads_as_text_and_a_dropped_picture_goes_through_the_image_pipeline() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [FS-07-10] Delete on a working tile stops its upload and takes it off the list
#[test]
#[ignore = "needs a running upload: B-33 (mock host)"]
fn delete_on_a_working_tile_stops_its_upload_and_takes_it_off_the_list() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-TASK-01] a task is Working with its status text in the tile tooltip while the host holds the upload, then Completed
#[test]
#[ignore = "needs a held upload: B-33 (mock host)"]
fn a_task_is_working_with_its_status_text_in_the_tile_tooltip_then_completed() {
    panic!("not ported yet: see the ignore reason");
}
