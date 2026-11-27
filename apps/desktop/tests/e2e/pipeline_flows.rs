//! Port of `$TS` `pipeline-flows.test.ts` (plan B-15, card R5-19): upload flows around the pipeline. Every case needs
//! the mock upload host (B-33) or the upload entries, so each is `#[ignore]`d with its owner.
#![cfg(feature = "e2e")]
#![allow(clippy::panic)]

/// Covers: [F-PIPE-24][F-PIPE-25][F-PIPE-32][FS-06-07] the file is deleted after a successful upload and kept when the upload fails
#[test]
#[ignore = "needs uploads: B-33 (mock host)"]
fn the_file_is_deleted_after_a_successful_upload_and_kept_when_the_upload_fails() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-TASK-02][F-TASK-03][FS-07-01] never more uploads at once than UploadLimit; the next starts as one ends
#[test]
#[ignore = "needs uploads: B-33 (mock host)"]
fn never_more_uploads_at_once_than_upload_limit_the_next_starts_as_one_ends() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-TASK-06][FS-07-02] Stop uploads ends a running upload as Stopped and keeps the file
#[test]
#[ignore = "needs uploads: B-33 (mock host)"]
fn stop_uploads_ends_a_running_upload_as_stopped_and_keeps_the_file() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-UP-02][FS-08-08] every file below the folder is uploaded on its own, without a zip
#[test]
#[ignore = "needs uploads: B-33 (mock host)"]
fn every_file_below_the_folder_is_uploaded_on_its_own_without_a_zip() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-UP-06][FS-08-09] FileUploadUseNamePattern renames the upload; ProcessImagesDuringFileUpload runs the image pipeline
#[test]
#[ignore = "needs uploads: B-33 (mock host)"]
fn file_upload_use_name_pattern_renames_the_upload_process_images_during_file_upload_runs_the_image_pipeline()
{
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-UP-08][FS-08-02] off: the clipboard picture is only uploaded; on: it runs the after-capture tasks first
#[test]
#[ignore = "needs uploads: B-33 (mock host)"]
fn off_the_clipboard_picture_is_only_uploaded_on_it_runs_the_after_capture_tasks_first() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-UP-39][F-UP-40][FS-08-12] every upload entry refuses with the message and nothing reaches the host
#[test]
#[ignore = "needs the upload entries and the mock host: B-33"]
fn every_upload_entry_refuses_with_the_message_and_nothing_reaches_the_host() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [FS-06-08] the output file replaces the captured file as the one that is uploaded
#[test]
#[ignore = "needs uploads: B-33 (mock host); the action itself is B-16"]
fn the_output_file_replaces_the_captured_file_as_the_one_that_is_uploaded() {
    panic!("not ported yet: see the ignore reason");
}
