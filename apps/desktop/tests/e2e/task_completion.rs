//! Port of `$TS` `task-completion.test.ts` (plan B-15, card R5-19): history, recent tasks, settings save and sounds on
//! completion. They all start from a finished upload (B-33), so every case is `#[ignore]`d with its owner.
#![cfg(feature = "e2e")]
#![allow(clippy::panic)]

/// Covers: [F-TASK-04] a completed upload is appended to the history with its link
#[test]
#[ignore = "needs uploads: B-33 (mock host); history window: B-34"]
fn a_completed_upload_is_appended_to_the_history_with_its_link() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-TASK-04] HistorySaveTasks off keeps the task out of the history
#[test]
#[ignore = "needs uploads: B-33 (mock host); history window: B-34"]
fn history_save_tasks_off_keeps_the_task_out_of_the_history() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-TASK-04] HistoryCheckURL skips a task that has no link
#[test]
#[ignore = "needs uploads: B-33 (mock host); history window: B-34"]
fn history_check_url_skips_a_task_that_has_no_link() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [FS-07-03] a failed upload shows an error toast with the first error and plays the error sound
#[test]
#[ignore = "needs a failing upload: B-33 (mock host)"]
fn a_failed_upload_shows_an_error_toast_with_the_first_error_and_plays_the_error_sound() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-TASK-05] RecentTasksMaxCount caps the list, newest first by default
#[test]
#[ignore = "needs finished tasks and the tray recent list: B-33 (mock host), B-30"]
fn recent_tasks_max_count_caps_the_list_newest_first_by_default() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [FS-16-07] RecentTasksTrayMenuMostRecentFirst off lists the oldest first
#[test]
#[ignore = "needs finished tasks and the tray recent list: B-33 (mock host), B-30"]
fn recent_tasks_tray_menu_most_recent_first_off_lists_the_oldest_first() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [FS-16-07] RecentTasksSave decides whether the list is kept in ApplicationConfig.json
#[test]
#[ignore = "needs finished tasks: B-33 (mock host)"]
fn recent_tasks_save_decides_whether_the_list_is_kept_in_application_config() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-TASK-08] the changed settings reach the file only when SaveSettingsAfterTaskCompleted is on
#[test]
#[ignore = "needs finished tasks: B-33 (mock host)"]
fn the_changed_settings_reach_the_file_only_when_save_settings_after_task_completed_is_on() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-TASK-10] the task-completed sound plays after an upload, and PlaySoundAfterUpload off silences it
#[test]
#[ignore = "needs uploads: B-33 (mock host)"]
fn the_task_completed_sound_plays_after_an_upload_and_play_sound_after_upload_off_silences_it() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-TASK-10] a custom file replaces the built-in sound
#[test]
#[ignore = "needs uploads: B-33 (mock host)"]
fn a_custom_file_replaces_the_built_in_sound() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [FS-07-08] the error sound is gated by PlaySoundAfterUpload
#[test]
#[ignore = "needs a failing upload: B-33 (mock host)"]
fn the_error_sound_is_gated_by_play_sound_after_upload() {
    panic!("not ported yet: see the ignore reason");
}
