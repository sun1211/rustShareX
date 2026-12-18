//! Port of `$TS` `task-completion.test.ts` (flow 07 §3/§6, flow 16 §4; F-TASK-04/05/08/10, FS-07-03/05/08, FS-16-07): what
//! happens when a task ends: the history rule, the error toast, the recent tasks (cap, order, persistence), saving the
//! settings once the queue is idle and the sounds. A custom image uploader on the mock host gives each upload a link, or
//! a failure on demand.
//!
//! The effects are read from the real `History.db`, the tray menu the app shows, `ApplicationConfig.json`, the sound
//! fake and the toast window. Cases that need something outside this suite are listed in `E2E-REPORT.md`.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use sx_e2e_client::harness::{read_application_config, trigger_job, wait_for};
use sx_e2e_client::main_window::tasks_of;
use sx_e2e_client::mock_http::MockReply;
use sx_e2e_client::pipeline::sound_log;
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};

#[path = "history_support.rs"]
mod history_support;
use history_support::stored;
#[path = "task_support.rs"]
mod task_support;
use task_support::{
    IMG_ROUTE, begin, input_file, set, toasts_shown, unique, upload_file, wait_toast_text, wait_toasts_shown,
};

static APP: FileSession = OnceLock::new();

/// The app launch of this file.
fn options() -> SessionOptions {
    task_support::options(env!("CARGO_BIN_EXE_sharex-desktop"))
}

/// The settings this file's cases flip start from these values (`$TS` `beforeEach`): the history keeps every task, the
/// recent list is kept and shown newest first, the settings are not saved after a task and the sounds are on.
fn begin_completion(s: &mut Session) -> Result<(), String> {
    // 1. The shared start: tasks, toast and image host, uploads on, a long toast
    begin(s)?;
    // 2. The history, recent-task, sound and save rules each case flips
    set(
        s,
        &[
            ("HistorySaveTasks", json!(true)),
            ("HistoryCheckURL", json!(false)),
            ("RecentTasksSave", json!(true)),
            ("RecentTasksMaxCount", json!(20)),
            ("RecentTasksShowInTrayMenu", json!(true)),
            ("RecentTasksTrayMenuMostRecentFirst", json!(true)),
            ("SaveSettingsAfterTaskCompleted", json!(false)),
            (
                "DefaultTaskSettings.GeneralSettings.PlaySoundAfterUpload",
                json!(true),
            ),
            (
                "DefaultTaskSettings.GeneralSettings.UseCustomTaskCompletedSound",
                json!(false),
            ),
            (
                "DefaultTaskSettings.GeneralSettings.CustomTaskCompletedSoundPath",
                json!(""),
            ),
            (
                "DefaultTaskSettings.GeneralSettings.UseCustomErrorSound",
                json!(false),
            ),
            (
                "DefaultTaskSettings.GeneralSettings.CustomErrorSoundPath",
                json!(""),
            ),
        ],
    )?;
    // 3. The recent list of an earlier case is gone, so a count is this case's own
    trigger_job(&mut s.client, "recent.clear", Value::Null)?;
    Ok(())
}

/// A small image file with a unique name in the scratch folder (`$TS` `inputImage`: the bytes are the text `content`).
fn input_image(s: &Session) -> PathBuf {
    input_file(s, &unique("done", "png"), b"content")
}

/// Waits until `count` tasks exist and every one has ended (completed, failed or stopped).
fn wait_tasks_ended(s: &mut Session, count: usize) -> Result<Vec<Value>, String> {
    // A toast keeps the app repainting, so the queue is read, not settled
    wait_for(Duration::from_secs(30), "the tasks ended", || {
        let list = tasks_of(&mut s.client).ok()?;
        let ended = |t: &Value| matches!(t["phase"].as_str(), Some("completed" | "failed" | "stopped"));
        (list.len() >= count && list.iter().all(ended)).then_some(list)
    })
}

/// Uploads one file and waits until the queue has ended it (`$TS` `uploadOne`).
fn upload_one(s: &mut Session) -> Result<PathBuf, String> {
    // 1. One more task than before; 2. wait for it to end
    let before = tasks_of(&mut s.client)?.len();
    let path = input_image(s);
    upload_file(s, &path)?;
    wait_tasks_ended(s, before + 1)?;
    Ok(path)
}

/// The links listed under Recent items of the tray menu, in the order shown (an uploaded task is named by its link).
fn recent_links(s: &mut Session) -> Result<Vec<String>, String> {
    let menu = s.client.call("tray.menu", json!({}))?;
    // The submenu of Recent items has one row per task
    let recent = menu["items"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|row| row["id"] == "recent")
        .ok_or("the tray menu has no Recent items")?;
    Ok(recent["children"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|row| row["label"].as_str().map(str::to_owned))
        .collect())
}

/// Uploads `count` files, each answered with its own numbered link, so the lists show which task is which; returns the
/// links in upload order.
fn upload_numbered(s: &mut Session, count: usize) -> Result<Vec<String>, String> {
    let base = s.server.url();
    let mut links = Vec::new();
    // One reply and one upload per link, so the order is the order of the uploads
    for n in 1..=count {
        let link = format!("{base}/r/{n}");
        s.server.reply(
            IMG_ROUTE,
            MockReply {
                body: json!({ "link": link }).to_string().into_bytes(),
                ..MockReply::default()
            },
        );
        upload_one(s)?;
        links.push(link);
    }
    Ok(links)
}

/// Covers: [F-TASK-04][FS-07-03] a completed upload is appended to the history with its link
#[test]
fn f_task_04_a_completed_upload_is_appended_to_the_history_with_its_link() {
    run_test(&APP, &options(), "task_completion", "history row", |s| {
        begin_completion(s)?;
        // 1. One upload
        let path = upload_one(s)?;
        // 2. The row carries the file and the link
        let rows = wait_for(Duration::from_secs(10), "the history row", || {
            let rows = stored(s);
            (!rows.is_empty()).then_some(rows)
        })?;
        let row = &rows[0].item;
        assert_eq!(row.file_path, path.to_string_lossy());
        assert_eq!(row.file_name, path.file_name().unwrap().to_string_lossy());
        assert_eq!(row.url, format!("{}/out/img", s.server.url()));
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-TASK-04] HistorySaveTasks off keeps the task out of the history
#[test]
fn f_task_04_history_save_tasks_off_keeps_the_task_out_of_the_history() {
    run_test(&APP, &options(), "task_completion", "history off", |s| {
        begin_completion(s)?;
        let before = stored(s).len();
        // 1. History off, then an upload
        set(s, &[("HistorySaveTasks", json!(false))])?;
        let skipped = upload_one(s)?;
        // 2. History on again: the next upload is recorded, which proves the first one had its chance and was not
        set(s, &[("HistorySaveTasks", json!(true))])?;
        let kept = upload_one(s)?;
        wait_for(Duration::from_secs(10), "the second row", || {
            (stored(s).len() > before).then_some(())
        })?;
        // 3. Exactly one row was appended, and it is the second file's
        let rows = stored(s);
        assert_eq!(rows.len(), before + 1, "{rows:?}");
        assert_eq!(rows[0].item.file_path, kept.to_string_lossy());
        assert!(rows.iter().all(|r| r.item.file_path != skipped.to_string_lossy()));
        Ok(())
    })
    .unwrap();
}

/// A save-only capture of the fake display (a local task: a file and no link).
fn local_capture(s: &mut Session) -> Result<(), String> {
    // The job's own flags name the save, as the original's PrintScreen with only SaveImageToFile does
    let settings = json!({ "UseDefaultAfterCaptureJob": false, "AfterCaptureJob": "SaveImageToFile" });
    let before = tasks_of(&mut s.client)?.len();
    // The file name carries the second (X17): a capture right after another one would meet its file and ask what to do
    // with the name, so each capture starts in a second of its own
    std::thread::sleep(Duration::from_millis(1100));
    trigger_job(
        &mut s.client,
        "capture.fullscreen",
        json!({ "settings": settings }),
    )?;
    wait_tasks_ended(s, before + 1).map(|_| ())
}

/// Covers: [F-TASK-04] HistoryCheckURL skips a task that has no link
#[test]
fn f_task_04_history_check_url_skips_a_task_that_has_no_link() {
    run_test(&APP, &options(), "task_completion", "history check url", |s| {
        begin_completion(s)?;
        let before = stored(s).len();
        // 1. A local capture (no upload) has a file but no link; without the check the file result is recorded
        local_capture(s)?;
        wait_for(Duration::from_secs(10), "the local task recorded", || {
            (stored(s).len() == before + 1).then_some(())
        })?;
        // 2. With the check on, the next one is not
        set(s, &[("HistoryCheckURL", json!(true))])?;
        local_capture(s)?;
        // 3. The check off again: the third capture is recorded, which proves the second one had its chance and was not
        set(s, &[("HistoryCheckURL", json!(false))])?;
        local_capture(s)?;
        wait_for(Duration::from_secs(10), "the third task recorded", || {
            (stored(s).len() >= before + 2).then_some(())
        })?;
        // 4. Two rows were appended in all, not three
        assert_eq!(stored(s).len(), before + 2);
        Ok(())
    })
    .unwrap();
}

/// Covers: [FS-07-03][F-TASK-10] a failed upload shows an error toast with the first error and plays the error sound
#[test]
fn fs_07_03_a_failed_upload_shows_an_error_toast_with_the_first_error_and_plays_the_error_sound() {
    run_test(&APP, &options(), "task_completion", "error toast", |s| {
        begin_completion(s)?;
        // 1. The host refuses the upload
        s.server.reply(
            IMG_ROUTE,
            MockReply {
                status: 500,
                body: b"denied".to_vec(),
                ..MockReply::default()
            },
        );
        upload_one(s)?;
        // 2. The toast says the task failed and carries an error text
        let texts = wait_toast_text(s, "Task failed")?;
        assert!(texts.len() >= 2, "no error text under the title: {texts:?}");
        // 3. The error sound was requested
        let log = sound_log(&mut s.client)?;
        assert_eq!(log, vec!["builtin:error".to_owned()]);
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-TASK-05] RecentTasksMaxCount caps the list, newest first by default
#[test]
fn f_task_05_recent_tasks_max_count_caps_the_list_newest_first_by_default() {
    run_test(&APP, &options(), "task_completion", "recent cap", |s| {
        begin_completion(s)?;
        // 1. Cap of two, three uploads with distinct links
        set(s, &[("RecentTasksMaxCount", json!(2))])?;
        let links = upload_numbered(s, 3)?;
        // 2. The oldest fell off; the newest is on top (the list is awaited whole: the tray menu follows the last task a
        //    frame or two after the task ended, so a list of two that still holds the older pair must not be read)
        let wanted = vec![links[2].clone(), links[1].clone()];
        let mut last = Vec::new();
        wait_for(
            Duration::from_secs(10),
            "the two newest links, newest first",
            || {
                last = recent_links(s).ok()?;
                (last == wanted).then_some(())
            },
        )
        .map_err(|e| format!("{e}: the tray menu held {last:?}"))
    })
    .unwrap();
}

/// Covers: [FS-16-07] RecentTasksTrayMenuMostRecentFirst off lists the oldest first
#[test]
fn fs_16_07_recent_tasks_tray_menu_most_recent_first_off_lists_the_oldest_first() {
    run_test(&APP, &options(), "task_completion", "recent order", |s| {
        begin_completion(s)?;
        // 1. The default order lists the newest first (so the oldest-first check below cannot pass by accident)
        set(s, &[("RecentTasksTrayMenuMostRecentFirst", json!(true))])?;
        let links = upload_numbered(s, 2)?;
        let newest_first = vec![links[1].clone(), links[0].clone()];
        wait_for(Duration::from_secs(10), "the newest first", || {
            (recent_links(s).ok()? == newest_first).then_some(())
        })?;
        // 2. Off: the same two tasks, the order they ran in
        set(s, &[("RecentTasksTrayMenuMostRecentFirst", json!(false))])?;
        wait_for(Duration::from_secs(10), "the oldest first", || {
            (recent_links(s).ok()? == links).then_some(())
        })?;
        Ok(())
    })
    .unwrap();
}

/// The `RecentTasks` member of `ApplicationConfig.json` as a list, `None` while the member is missing or null.
fn saved_recent(s: &Session) -> Option<Vec<Value>> {
    let doc = read_application_config(&s.personal_folder).ok()??;
    doc["RecentTasks"].as_array().cloned()
}

/// Covers: [FS-16-07][F-TASK-05] RecentTasksSave decides whether the list is kept in ApplicationConfig.json
#[test]
fn fs_16_07_recent_tasks_save_decides_whether_the_list_is_kept_in_application_config() {
    run_test(&APP, &options(), "task_completion", "recent save", |s| {
        begin_completion(s)?;
        // 1. Save on, settings written after the task
        set(
            s,
            &[
                ("RecentTasksSave", json!(true)),
                ("SaveSettingsAfterTaskCompleted", json!(true)),
            ],
        )?;
        let links = upload_numbered(s, 1)?;
        let kept = wait_for(Duration::from_secs(10), "RecentTasks saved", || {
            saved_recent(s).filter(|list| !list.is_empty())
        })?;
        assert_eq!(kept.len(), 1, "{kept:?}");
        assert_eq!(kept[0]["URL"], links[0].as_str());
        // 2. Save off: the next write drops the list
        set(s, &[("RecentTasksSave", json!(false))])?;
        upload_one(s)?;
        wait_for(Duration::from_secs(10), "RecentTasks dropped", || {
            saved_recent(s).is_none_or(|list| list.is_empty()).then_some(())
        })
    })
    .unwrap();
}

/// How many saves wrote a settings file since the app started (`SettingsState.saves`).
fn saves(s: &mut Session) -> Result<u64, String> {
    let state = s.client.call("state.inspect", json!({}))?;
    state["slices"]["sx_feature_settings::state::SettingsState"]["saves"]
        .as_u64()
        .ok_or_else(|| format!("no saves counter in {state}"))
}

/// How long the save counter must stand still to count as settled: longer than the settings' own 500 ms debounce.
const QUIET: Duration = Duration::from_millis(1500);

/// Waits until the save counter has not moved for [`QUIET`] and returns it.
fn quiet_saves(s: &mut Session) -> Result<u64, String> {
    let mut last = saves(s)?;
    let mut since = Instant::now();
    // The counter moving restarts the quiet period
    wait_for(Duration::from_secs(30), "the saves settled", || {
        let now = saves(s).ok()?;
        // A save in between: start counting the quiet again
        if now != last {
            last = now;
            since = Instant::now();
            // Not settled yet
            return None;
        }
        (since.elapsed() >= QUIET).then_some(now)
    })
}

/// Covers: [F-TASK-08][FS-07-05] the settings are saved once after a task, and only when SaveSettingsAfterTaskCompleted is on
#[test]
fn f_task_08_the_settings_are_saved_once_after_a_task_only_when_save_settings_after_task_completed_is_on() {
    run_test(&APP, &options(), "task_completion", "save after task", |s| {
        begin_completion(s)?;
        // 1. Off: the edits of the setup have saved themselves (500 ms after the last edit); the counter is settled. The
        //    recent list is not kept either: a kept list is written to the settings 500 ms after a task, which is a save of its
        //    own and would hide whether the end of the task saved
        set(
            s,
            &[
                ("SaveSettingsAfterTaskCompleted", json!(false)),
                ("RecentTasksSave", json!(false)),
            ],
        )?;
        let off = quiet_saves(s)?;
        // 2. A task ends with the switch off: nothing was saved by its end
        let shown = toasts_shown(s)?;
        upload_one(s)?;
        wait_toasts_shown(s, shown + 1)?;
        assert_eq!(quiet_saves(s)?, off, "a finished task saved with the switch off");
        // 3. On: the edit of the switch saves itself; the counter settles again
        set(s, &[("SaveSettingsAfterTaskCompleted", json!(true))])?;
        let on = quiet_saves(s)?;
        // 4. A task ends with no edit in between: the settings are saved after it
        upload_one(s)?;
        wait_for(Duration::from_secs(10), "the save after the task", || {
            (saves(s).ok()? > on).then_some(())
        })?;
        // One save writes every settings file (application, uploaders, hotkeys), and no second one follows
        assert_eq!(
            quiet_saves(s)?,
            on + 3,
            "the end of one task must save every file exactly once"
        );
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-TASK-10][FS-07-08] the task-completed sound plays after an upload, and PlaySoundAfterUpload off silences it
#[test]
fn f_task_10_the_task_completed_sound_plays_after_an_upload_and_play_sound_after_upload_off_silences_it() {
    run_test(&APP, &options(), "task_completion", "sound", |s| {
        begin_completion(s)?;
        // 1. Enabled: the built-in sound is requested
        let shown = toasts_shown(s)?;
        upload_one(s)?;
        wait_for(Duration::from_secs(10), "the completed sound", || {
            (sound_log(&mut s.client).ok()? == vec!["builtin:taskCompleted".to_owned()]).then_some(())
        })?;
        // 2. Disabled: a second upload adds no sound
        set(
            s,
            &[(
                "DefaultTaskSettings.GeneralSettings.PlaySoundAfterUpload",
                json!(false),
            )],
        )?;
        upload_one(s)?;
        // 3. Its completion ran (the second toast is up, and the sound is decided in the same step), with no new sound
        wait_toasts_shown(s, shown + 2)?;
        assert_eq!(
            sound_log(&mut s.client)?,
            vec!["builtin:taskCompleted".to_owned()]
        );
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-TASK-10] a custom file replaces the built-in sound
#[test]
fn f_task_10_a_custom_file_replaces_the_built_in_sound() {
    run_test(&APP, &options(), "task_completion", "custom sound", |s| {
        begin_completion(s)?;
        // 1. A custom file for the completed sound
        let file = input_file(s, "ding.wav", b"RIFF0000WAVEfmt ");
        set(
            s,
            &[
                (
                    "DefaultTaskSettings.GeneralSettings.UseCustomTaskCompletedSound",
                    json!(true),
                ),
                (
                    "DefaultTaskSettings.GeneralSettings.CustomTaskCompletedSoundPath",
                    json!(file.to_string_lossy()),
                ),
            ],
        )?;
        // 2. The sound player gets the file, not the built-in name
        upload_one(s)?;
        wait_for(Duration::from_secs(10), "the custom sound", || {
            let want = format!("file:{}", file.to_string_lossy());
            (sound_log(&mut s.client).ok()? == vec![want]).then_some(())
        })
    })
    .unwrap();
}

/// Covers: [FS-07-08] the error sound is gated by PlaySoundAfterUpload
#[test]
fn fs_07_08_the_error_sound_is_gated_by_play_sound_after_upload() {
    run_test(&APP, &options(), "task_completion", "error sound gate", |s| {
        begin_completion(s)?;
        // 1. A failing upload with the sound off
        s.server.reply(
            IMG_ROUTE,
            MockReply {
                status: 500,
                body: b"denied".to_vec(),
                ..MockReply::default()
            },
        );
        set(
            s,
            &[(
                "DefaultTaskSettings.GeneralSettings.PlaySoundAfterUpload",
                json!(false),
            )],
        )?;
        let shown = toasts_shown(s)?;
        upload_one(s)?;
        // 2. The failure itself is on record, and its toast came (so the completion ran) without a sound
        let tasks = tasks_of(&mut s.client)?;
        assert!(tasks.iter().any(|t| t["phase"] == "failed"), "{tasks:?}");
        wait_toasts_shown(s, shown + 1)?;
        assert_eq!(sound_log(&mut s.client)?, Vec::<String>::new());
        Ok(())
    })
    .unwrap();
}
