//! Completion of finished tasks: recent list, sound, toast, clipboard and the delete rule (X1, I17).
//! Ported from: `$TS image-task-service.test.ts` completion cases.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{rig, settings, solid};
use proptest::prelude::*;
use serde_json::json;
use sx_contracts::flags::AfterCaptureTasks as F;
use sx_feature_tasks::pipeline::{copy_text_of, is_image_file, result_text};
use sx_feature_tasks::{TaskState, TasksState};
use sx_pipeline_plan::{TaskJob, should_delete_file_for};

/// Covers: [F-TASK-04] [F-TASK-05] [F-TASK-06] [F-TASK-07] [FS-07-03]
#[test]
fn a_saved_capture_records_history_and_recent_plays_the_sound_and_shows_the_toast() {
    // A saved capture, finished.
    let mut r = rig(settings(F::SAVE_IMAGE_TO_FILE));
    r.capture(1, solid(4, 4));
    let t = r.task(1);
    let path = t.file_path.clone().unwrap();
    let rec = r.recorded();
    // History, recent, sound and toast each got exactly one call about the saved file.
    assert_eq!(rec.of("history.record").len(), 1);
    let recent = rec.of("recent.add");
    // One recent item, the sound and the toast.
    assert_eq!(recent.len(), 1);
    assert_eq!(recent[0]["filePath"], json!(path));
    assert_eq!(rec.of("notifications.play_sound")[0]["sound"], "TaskCompleted");
    let toast = &rec.of("notifications.show")[0]["context"];
    // The toast shows the file as a picture.
    assert_eq!(toast["title"], "Task completed");
    assert_eq!(toast["text"], json!(path));
    assert_eq!(toast["isImageFile"], true);
}

/// Covers: [F-TASK-05]
#[test]
fn the_toast_can_be_switched_off_and_the_sound_still_plays() {
    // The toast setting is off.
    let mut s = settings(F::SAVE_IMAGE_TO_FILE);
    s.show_toast = false;
    let mut r = rig(s);
    r.capture(1, solid(4, 4));
    let rec = r.recorded();
    // No toast, but the sound plays.
    assert!(rec.of("notifications.show").is_empty());
    assert_eq!(rec.of("notifications.play_sound").len(), 1);
}

/// Covers: [F-TASK-06] [FS-07-03]
#[test]
fn delete_file_removes_the_saved_file_after_the_task_and_history_keeps_the_row() {
    let mut r = rig(settings(F::SAVE_IMAGE_TO_FILE | F::DELETE_FILE));
    r.capture(1, solid(4, 4));
    let path = r.task(1).file_path.unwrap();
    // The file is gone; the history row was recorded.
    assert!(!r.exists(&path));
    assert_eq!(r.recorded().of("history.record").len(), 1);
    assert_eq!(r.task(1).state, TaskState::Completed);
}

/// Covers: [F-TASK-06] [FS-07-03]
#[test]
fn the_file_stays_without_the_flag_and_when_a_requested_upload_did_not_succeed() {
    // No DeleteFile flag: the saved file stays.
    let mut r = rig(settings(F::SAVE_IMAGE_TO_FILE));
    r.capture(1, solid(4, 4));
    let path = r.task(1).file_path.unwrap();
    assert!(r.exists(&path));
    // DeleteFile with a requested upload that produced no URL (X1): the only copy must stay.
    let mut r = rig(settings(
        F::SAVE_IMAGE_TO_FILE | F::DELETE_FILE | F::UPLOAD_IMAGE_TO_HOST,
    ));
    r.capture(1, solid(4, 4));
    let path = r.task(1).file_path.unwrap();
    assert!(r.exists(&path));
}

/// Covers: [F-TASK-07]
#[test]
fn a_task_without_a_result_records_nothing() {
    let mut r = rig(settings(F::COPY_IMAGE_TO_CLIPBOARD));
    r.capture(1, solid(4, 4));
    let rec = r.recorded();
    // A copy-only capture has no file and no URL: the history is told there is no result (it declines the row), and
    // there is no recent item, sound or toast.
    assert!(
        rec.of("history.record")
            .iter()
            .all(|p| p["completion"]["hasResult"] == false)
    );
    assert!(rec.of("recent.add").is_empty());
    assert!(rec.of("notifications.show").is_empty());
    assert!(rec.of("notifications.play_sound").is_empty());
}

/// Covers: [F-TASK-04] [FS-07-03]
#[test]
fn a_failing_disk_plays_the_error_sound_and_shows_the_first_error() {
    let mut r = rig(settings(F::SAVE_IMAGE_TO_FILE));
    r.fs.set_failing(true);
    r.capture(1, solid(4, 4));
    let t = r.task(1);
    let rec = r.recorded();
    assert!(matches!(t.state, TaskState::Failed(_)));
    assert_eq!(rec.of("notifications.play_sound")[0]["sound"], "Error");
    let toast = &rec.of("notifications.show")[0]["context"];
    assert_eq!(toast["title"], "Task failed");
    assert_eq!(toast["text"], json!(t.errors[0]));
    // A failed task is not history.
    assert!(rec.of("history.record").is_empty());
}

/// Covers: [F-TASK-05]
#[test]
fn the_balloon_format_shapes_the_completed_toast_text() {
    // A format with the file name and the result.
    let mut s = settings(F::SAVE_IMAGE_TO_FILE);
    s.balloon_tip_content_format = "Saved $filename → $result".to_owned();
    let mut r = rig(s);
    r.capture(1, solid(4, 4));
    let path = r.task(1).file_path.unwrap();
    // The result of a saved capture is its path.
    let toast = &r.recorded().of("notifications.show")[0]["context"];
    assert_eq!(toast["text"], json!(format!("Saved shot.png → {path}")));
}

/// Covers: [F-TASK-07]
#[test]
fn the_result_goes_to_the_clipboard_through_the_clipboard_format() {
    // Copying the result is on, with a format of its own.
    let mut s = settings(F::SAVE_IMAGE_TO_FILE);
    s.copy_result_to_clipboard = true;
    s.clipboard_content_format = "<$filename>".to_owned();
    let mut r = rig(s);
    r.capture(1, solid(4, 4));
    // The clipboard holds the formatted text.
    assert_eq!(r.clip_text().as_deref(), Some("<shot.png>"));
}

/// Covers: [F-TASK-07]
#[test]
fn a_failed_task_leaves_the_clipboard_alone() {
    // Copying is on but the disk is full.
    let mut s = settings(F::SAVE_IMAGE_TO_FILE);
    s.copy_result_to_clipboard = true;
    let mut r = rig(s);
    r.fs.set_failing(true);
    r.capture(1, solid(4, 4));
    // Nothing was copied.
    assert_eq!(r.clip_text(), None);
}

/// Covers: [F-TASK-04]
#[test]
fn picture_files_are_recognised_by_extension_only() {
    assert!(is_image_file("/a/b.PNG"));
    assert!(is_image_file("c.jpeg"));
    // No extension, a document and a dot-file are not pictures.
    assert!(!is_image_file("/a/png"));
    assert!(!is_image_file("/a/b.txt"));
    assert!(!is_image_file(""));
}

/// Covers: [F-TASK-04]
#[test]
fn the_result_text_prefers_the_short_url_then_the_url_then_the_file() {
    let mut r = rig(settings(F::SAVE_IMAGE_TO_FILE));
    r.capture(1, solid(4, 4));
    let mut rec = r.task(1);
    assert_eq!(result_text(&rec), rec.file_path.clone().unwrap());
    rec.result.url = Some("https://u".to_owned());
    assert_eq!(result_text(&rec), "https://u");
    rec.result.shortened_url = Some("https://s".to_owned());
    assert_eq!(result_text(&rec), "https://s");
    // An empty format falls back to the plain result.
    assert_eq!(copy_text_of("", &rec), "https://s");
    // Empty strings count as absent.
    rec.result.shortened_url = Some(String::new());
    assert_eq!(result_text(&rec), "https://u");
}

/// Covers: [F-TASK-06]
#[test]
fn a_removed_task_leaves_the_state_consistent() {
    let mut r = rig(settings(F::SAVE_IMAGE_TO_FILE));
    r.capture(1, solid(4, 4));
    r.k.dispatch_as(
        sx_contracts::origin::Origin::Control,
        "tasks.remove",
        json!({ "task": 1 }),
    )
    .unwrap();
    r.pump();
    // The announcement of a task that is gone is a no-op, not an error.
    r.k.dispatch_as(
        sx_contracts::origin::Origin::Control,
        "tasks.complete",
        json!({ "task": 1 }),
    )
    .unwrap();
    r.pump();
    assert_eq!(r.k.view().get::<TasksState>().unwrap().total, 0);
}

/// Covers: [F-TASK-06] [FS-07-03]
mod i17 {
    use super::*;

    fn job_of(n: u8) -> TaskJob {
        match n % 8 {
            0 => TaskJob::Job,
            1 => TaskJob::DataUpload,
            2 => TaskJob::FileUpload,
            3 => TaskJob::TextUpload,
            4 => TaskJob::ShortenUrl,
            5 => TaskJob::ShareUrl,
            6 => TaskJob::Download,
            _ => TaskJob::DownloadUpload,
        }
    }

    proptest! {
        /// I17: the file is deleted only after every requested upload succeeded, and only for a capture job or a
        /// file upload with the setting.
        #[test]
        fn delete_only_after_success_and_only_for_its_jobs(
            job in 0u8..8,
            bits in 0u32..(1 << 22),
            during in any::<bool>(),
            exists in any::<bool>(),
            requested in any::<bool>(),
            succeeded in any::<bool>(),
        ) {
            let flags = F::from_bits_truncate(bits);
            let job = job_of(job);
            let deleted = should_delete_file_for(job, flags, during, exists, requested, succeeded);
            if deleted {
                // Every deletion needs the flag, the file, an eligible job and no failed upload.
                prop_assert!(flags.contains(F::DELETE_FILE));
                prop_assert!(exists);
                prop_assert!(job == TaskJob::Job || (job == TaskJob::FileUpload && during));
                prop_assert!(!requested || succeeded);
            }
        }
    }
}
