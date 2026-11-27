//! File and text jobs: the steps that act on an existing file, clipboard formats and the text task.
//! Ported from: `$TS image-task-service.test.ts` file-job cases and `task-completion` text jobs.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{rig, settings};
use serde_json::json;
use sx_contracts::flags::AfterCaptureTasks as F;
use sx_contracts::origin::Origin;
use sx_feature_tasks::pipeline::{plan_file_steps, plan_text_steps};
use sx_feature_tasks::{FailKind, TaskState};

/// Starts a file task on `path`.
fn start_file(r: &mut common::Rig, task: u64, path: &str) {
    r.k.dispatch_as(
        Origin::Control,
        "tasks.start_file",
        json!({ "task": task, "path": path }),
    )
    .unwrap();
    r.pump();
}

/// Puts the input file in place.
fn seed(r: &common::Rig) {
    r.fs.seed(std::path::Path::new("/in/a.png"), b"x");
}

/// Starts a text task.
fn start_text(r: &mut common::Rig, task: u64, text: &str) {
    r.k.dispatch_as(
        Origin::Control,
        "tasks.add",
        json!({
            "id": task, "job": "TextUpload", "dataType": "text", "fileName": "text",
            "plan": { "named": { "name": "text-task", "input": null } },
            "payload": { "text": text },
        }),
    )
    .unwrap();
    r.pump();
}

/// Names of the planned steps.
fn kinds(steps: &[sx_feature_tasks::StepSpec]) -> Vec<String> {
    steps.iter().map(|s| s.kind.clone()).collect()
}

/// Covers: [F-PIPE-17]
#[test]
fn the_file_plan_runs_one_clipboard_format_and_the_reveal() {
    // File wins over path and folder; the reveal follows.
    let steps = plan_file_steps(
        F::COPY_FILE_TO_CLIPBOARD | F::COPY_FILE_PATH_TO_CLIPBOARD | F::SHOW_IN_EXPLORER,
        false,
        false,
    );
    assert_eq!(kinds(&steps), ["copy-file", "show-in-explorer"]);
    // Actions only with an active program; the clear comes first on upload.
    let steps = plan_file_steps(F::PERFORM_ACTIONS | F::UPLOAD_IMAGE_TO_HOST, true, true);
    assert_eq!(kinds(&steps), ["clear-clipboard", "run-actions"]);
    assert!(plan_file_steps(F::PERFORM_ACTIONS, false, false).is_empty());
}

/// Covers: [F-PIPE-17]
#[test]
fn the_text_plan_saves_a_file_only_when_asked() {
    assert!(kinds(&plan_text_steps(false, false)).is_empty());
    assert_eq!(kinds(&plan_text_steps(true, false)), ["save-text"]);
    assert_eq!(
        kinds(&plan_text_steps(true, true)),
        ["clear-clipboard", "save-text"]
    );
}

/// Covers: [F-PIPE-18]
#[test]
fn copy_path_puts_the_path_on_the_clipboard() {
    // A file in place and the path-copy flag.
    let mut r = rig(settings(F::COPY_FILE_PATH_TO_CLIPBOARD));
    seed(&r);
    start_file(&mut r, 1, "/in/a.png");
    assert_eq!(r.task(1).state, TaskState::Completed);
    assert_eq!(r.clip_text().as_deref(), Some("/in/a.png"));
}

/// Covers: [F-PIPE-18]
#[test]
fn copy_folder_puts_the_folder_on_the_clipboard() {
    let mut r = rig(settings(F::COPY_FOLDER_PATH_TO_CLIPBOARD));
    seed(&r);
    start_file(&mut r, 1, "/in/a.png");
    assert_eq!(r.clip_text().as_deref(), Some("/in"));
}

/// Covers: [F-PIPE-18]
#[test]
fn show_in_explorer_reveals_the_file() {
    // A file in place and the reveal flag.
    let mut r = rig(settings(F::SHOW_IN_EXPLORER));
    seed(&r);
    start_file(&mut r, 1, "/in/a.png");
    assert_eq!(r.task(1).state, TaskState::Completed);
    assert_eq!(r.launcher.calls().len(), 1);
}

/// Covers: [F-PIPE-19]
#[test]
fn a_vanished_file_skips_the_file_jobs_without_failing() {
    let mut r = rig(settings(F::COPY_FILE_PATH_TO_CLIPBOARD | F::SHOW_IN_EXPLORER));
    // The file was never there: nothing is copied or revealed.
    start_file(&mut r, 1, "/in/gone.png");
    assert_eq!(r.task(1).state, TaskState::Completed);
    assert_eq!(r.clip_text(), None);
    assert!(r.launcher.calls().is_empty());
}

/// Covers: [F-PIPE-19]
#[test]
fn actions_run_on_the_file_and_a_failing_program_fails_the_task_but_keeps_the_file() {
    let mut s = settings(F::PERFORM_ACTIONS);
    s.has_active_actions = true;
    let mut r = rig(s);
    seed(&r);
    *r.hooks.fail_actions.lock().unwrap() = true;
    start_file(&mut r, 1, "/in/a.png");
    assert_eq!(r.task(1).state, TaskState::Failed(FailKind::Step));
    // The user's file is untouched.
    assert!(r.exists("/in/a.png"));
}

/// Covers: [F-PIPE-19]
#[test]
fn actions_run_through_the_hook_on_an_existing_file() {
    // An active program is configured.
    let mut s = settings(F::PERFORM_ACTIONS);
    s.has_active_actions = true;
    let mut r = rig(s);
    seed(&r);
    start_file(&mut r, 1, "/in/a.png");
    assert_eq!(r.task(1).state, TaskState::Completed);
    assert!(r.hooks.calls.lock().unwrap().contains(&"run-actions".to_owned()));
}

/// Covers: [F-PIPE-20]
#[test]
fn a_text_task_saves_its_text_as_a_file_with_a_counter_on_a_taken_name() {
    let mut s = settings(F::empty());
    s.text_task_save_as_file = true;
    let mut r = rig(s);
    start_text(&mut r, 1, "hello");
    let first = r.task(1).file_path.unwrap();
    assert_eq!(first, "/shots/shot.txt");
    assert_eq!(r.file(&first), b"hello");
    // The same name again must not overwrite the first text.
    start_text(&mut r, 2, "again");
    let second = r.task(2).file_path.unwrap();
    assert_ne!(second, first);
    assert_eq!(r.file(&first), b"hello");
    assert_eq!(r.file(&second), b"again");
}

/// Covers: [F-PIPE-20]
#[test]
fn a_text_task_without_the_setting_makes_no_file_and_a_full_disk_fails_it() {
    let mut r = rig(settings(F::empty()));
    start_text(&mut r, 1, "hello");
    assert!(r.task(1).file_path.is_none());
    // With the setting on and a failing disk the task fails, nothing is half written.
    let mut s = settings(F::empty());
    s.text_task_save_as_file = true;
    let mut r = rig(s);
    r.fs.set_failing(true);
    start_text(&mut r, 1, "hello");
    assert!(matches!(r.task(1).state, TaskState::Failed(FailKind::Step)));
    assert!(!r.exists("/shots/shot.txt"));
}

/// Covers: [F-PIPE-21]
#[test]
fn the_clipboard_is_cleared_before_an_upload_task_when_asked() {
    use sx_platform::clipboard::Clipboard;
    // An old value on the clipboard and the auto-clear setting.
    let mut s = settings(F::UPLOAD_IMAGE_TO_HOST);
    s.auto_clear_clipboard = true;
    let mut r = rig(s);
    r.clipboard.write_text("stale").unwrap();
    seed(&r);
    start_file(&mut r, 1, "/in/a.png");
    // The stale value is gone.
    assert_eq!(r.clip_text(), None);
}
