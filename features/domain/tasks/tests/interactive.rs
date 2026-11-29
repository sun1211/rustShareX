//! The two questions in front of an image task: the quick task menu and the after-capture window (gap G13, plan B1).
//!
//! Ported from: `$TS packages/core/test/services/image-task-service.test.ts` ("interactive steps": the quick task menu
//! applies a preset for this run, cancel creates no task, Continue keeps the flags; the after-capture window renames
//! the file, changes the flags or cancels) and `apps/desktop/e2e/interaction-dialogs.test.ts`. Every case runs the real
//! step executors on the test kernel and answers the way the windows do (`tasks.answer`).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{Rig, rig, settings, solid};
use serde_json::{Value, json};
use std::path::Path;
use sx_contracts::flags::AfterCaptureTasks as F;
use sx_feature_tasks::pipeline::quick_task_presets_of;
use sx_feature_tasks::{AwaitKind, TaskState};
use sx_pipeline_plan::QuickTaskInfo;
use sx_platform::clipboard::Clipboard;

/// A preset of the settings.
fn preset(name: &str, capture: &str, upload: &str) -> QuickTaskInfo {
    QuickTaskInfo {
        name: Some(name.to_owned()),
        after_capture_tasks: capture.to_owned(),
        after_upload_tasks: upload.to_owned(),
    }
}

/// The presets of the original's menu that the cases use: Save, Copy image and a divider.
fn presets() -> Vec<QuickTaskInfo> {
    vec![
        preset("Save", "SaveImageToFile", "None"),
        preset("Copy image", "CopyImageToClipboard", "None"),
        preset("", "None", "None"),
        // Pauses at the editor, so the run's flags can be read while the task is still alive
        preset(
            "Save and edit",
            "SaveImageToFile, AnnotateImage",
            "CopyURLToClipboard",
        ),
    ]
}

/// A rig whose settings carry `flags` and whose menu lists [`presets`].
fn rig_with_menu(flags: F) -> Rig {
    let r = rig(settings(flags));
    r.pipe.set_quick_task_presets(presets());
    r
}

/// The answer of the quick task menu for the preset at `index`.
fn pick(index: usize) -> Value {
    json!({ "choice": format!("preset:{index}") })
}

/// The answer the after-capture window gives for Continue.
fn window_answer(file_name: &str, after_capture: &str, after_upload: &str) -> Value {
    json!({ "choice": json!({
        "fileName": file_name,
        "afterCapture": after_capture,
        "afterUpload": after_upload,
        "destination": null,
    }).to_string() })
}

/// The `dialog` object of a task's payload.
fn dialog(r: &Rig, task: u64) -> Value {
    r.task(task).payload["dialog"].clone()
}

/// True when the picture is on the clipboard.
fn clipboard_has_image(r: &Rig) -> bool {
    r.clipboard.read_image().unwrap().is_some()
}

/// True when the task is gone from the queue (nothing was kept of it).
fn gone(r: &Rig, task: u64) -> bool {
    r.state().queue.get(sx_contracts::ids::TaskId(task)).is_none()
}

/// Covers: [F-PIPE-01] [FS-06-02] the quick task menu is asked before any work runs, with the presets of the settings
#[test]
fn a_quick_task_flag_asks_the_menu_before_any_work() {
    let mut r = rig_with_menu(F::SHOW_QUICK_TASK_MENU | F::SAVE_IMAGE_TO_FILE | F::COPY_IMAGE_TO_CLIPBOARD);
    r.capture(1, solid(8, 8));
    // 1. The task waits at the menu
    assert_eq!(r.task(1).state, TaskState::AwaitingUser(AwaitKind::QuickTask));
    // 2. Nothing ran: no file, nothing on the clipboard
    assert!(!r.exists("/shots/shot.png"));
    assert!(!clipboard_has_image(&r));
    // 3. The window gets the presets in their stored order, the divider included
    let names: Vec<String> = dialog(&r, 1)["presets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(names, ["Save", "Copy image", "", "Save and edit"]);
}

/// Covers: [F-PIPE-01] [FS-06-02] a preset replaces the flags for this run only: Save writes the file, the clipboard stays empty
#[test]
fn a_preset_replaces_the_flags_for_this_run_only() {
    let mut r = rig_with_menu(F::SHOW_QUICK_TASK_MENU | F::COPY_IMAGE_TO_CLIPBOARD);
    r.capture(1, solid(8, 8));
    // 1. The Save preset: the clipboard-only flag of the settings is replaced
    r.answer(1, pick(0));
    assert_eq!(r.task(1).state, TaskState::Completed);
    assert_eq!(r.task(1).file_path.as_deref(), Some("/shots/shot.png"));
    assert!(!clipboard_has_image(&r));
    // 2. The settings were not touched
    assert_eq!(
        r.pipe.settings().flags(),
        F::SHOW_QUICK_TASK_MENU | F::COPY_IMAGE_TO_CLIPBOARD
    );
    // 3. The next capture asks again and starts from the settings
    r.capture(2, solid(8, 8));
    assert_eq!(r.task(2).state, TaskState::AwaitingUser(AwaitKind::QuickTask));
}

/// Covers: [F-PIPE-01] [FS-06-02] the run's flag sets are the preset's both (capture and upload), the menu flag consumed
#[test]
fn a_preset_gives_the_run_its_own_capture_and_upload_flags() {
    let mut r = rig_with_menu(F::SHOW_QUICK_TASK_MENU | F::COPY_IMAGE_TO_CLIPBOARD);
    r.capture(1, solid(8, 8));
    // The preset edits, so the task pauses at the editor and is alive to be read
    r.answer(1, pick(3));
    assert_eq!(r.task(1).state, TaskState::AwaitingUser(AwaitKind::Editor));
    let task = sx_contracts::ids::TaskId(1);
    assert_eq!(r.pipe.flags_for(task), F::SAVE_IMAGE_TO_FILE | F::ANNOTATE_IMAGE);
    assert_eq!(
        r.pipe.after_upload_for(task),
        Some(sx_contracts::flags::AfterUploadTasks::COPY_URL_TO_CLIPBOARD)
    );
    // The capture reached the disk before the editor opened (persist before risk), and the settings kept their flags
    assert!(r.task(1).persisted);
    assert_eq!(
        r.pipe.settings().flags(),
        F::SHOW_QUICK_TASK_MENU | F::COPY_IMAGE_TO_CLIPBOARD
    );
}

/// Covers: [F-PIPE-01] [FS-06-02] Continue keeps the configured flags
#[test]
fn continue_keeps_the_configured_flags() {
    let mut r = rig_with_menu(F::SHOW_QUICK_TASK_MENU | F::COPY_IMAGE_TO_CLIPBOARD);
    r.capture(1, solid(8, 8));
    r.answer(1, json!({ "choice": "continue" }));
    // The settings said copy: the picture is on the clipboard and nothing was saved
    assert_eq!(r.task(1).state, TaskState::Completed);
    assert!(clipboard_has_image(&r));
    assert_eq!(r.task(1).file_path, None);
}

/// Covers: [F-PIPE-01] [FS-06-02] cancel creates no task: the queue never keeps the capture and nothing is saved
#[test]
fn cancelling_the_menu_drops_the_task_and_saves_nothing() {
    let mut r = rig_with_menu(F::SHOW_QUICK_TASK_MENU | F::SAVE_IMAGE_TO_FILE);
    r.capture(1, solid(8, 8));
    r.answer(1, json!("cancel"));
    // 1. No record, no row in the shared task list
    assert!(gone(&r, 1));
    assert!(r.state().queue.records.is_empty());
    // 2. Nothing reached the disk or the clipboard, and the pixels are released
    assert!(!r.exists("/shots/shot.png"));
    assert!(!clipboard_has_image(&r));
    assert!(r.pipe.task_image(sx_contracts::ids::TaskId(1)).is_none());
    // 3. The capture is not announced as a finished task (no history row, no toast)
    assert!(r.recorded().of("history.record").is_empty());
}

/// Covers: [F-PIPE-01] [FS-06-02] the menu shows once per capture: a preset that names the menu does not bring it back
#[test]
fn a_preset_that_names_the_menu_does_not_ask_again() {
    let mut r = rig_with_menu(F::SHOW_QUICK_TASK_MENU);
    r.pipe
        .set_quick_task_presets(vec![preset("Loop", "ShowQuickTaskMenu, SaveImageToFile", "None")]);
    r.capture(1, solid(8, 8));
    r.answer(1, pick(0));
    // The menu flag of the preset was dropped: the task saved and ended
    assert_eq!(r.task(1).state, TaskState::Completed);
    assert!(r.exists("/shots/shot.png"));
}

/// Covers: [F-PIPE-02] [FS-06-02] the window follows the menu when the flags still ask for it, and each shows once
#[test]
fn the_after_capture_window_follows_the_menu_and_neither_comes_back() {
    let mut r = rig_with_menu(F::SHOW_QUICK_TASK_MENU | F::SHOW_AFTER_CAPTURE_WINDOW | F::SAVE_IMAGE_TO_FILE);
    r.capture(1, solid(8, 8));
    // 1. The menu first
    assert_eq!(r.task(1).state, TaskState::AwaitingUser(AwaitKind::QuickTask));
    r.answer(1, json!({ "choice": "continue" }));
    // 2. Then the window, with the flags the settings had
    assert_eq!(r.task(1).state, TaskState::AwaitingUser(AwaitKind::AfterCapture));
    r.answer(1, window_answer("shot.png", "SaveImageToFile", "None"));
    // 3. Then the work: neither question is asked a second time
    assert_eq!(r.task(1).state, TaskState::Completed);
    assert!(r.exists("/shots/shot.png"));
}

/// Covers: [F-PIPE-02] [FS-06-02] a preset that names the window brings the window; the menu's flags are consumed
#[test]
fn a_preset_that_names_the_window_asks_the_window() {
    let mut r = rig_with_menu(F::SHOW_QUICK_TASK_MENU);
    r.pipe.set_quick_task_presets(vec![preset(
        "Review",
        "ShowAfterCaptureWindow, SaveImageToFile",
        "None",
    )]);
    r.capture(1, solid(8, 8));
    r.answer(1, pick(0));
    assert_eq!(r.task(1).state, TaskState::AwaitingUser(AwaitKind::AfterCapture));
    // The window lists the flags of this run: the preset's
    let flags = dialog(&r, 1)["afterCapture"].as_str().unwrap().to_owned();
    assert!(flags.contains("SaveImageToFile"), "{flags}");
}

/// Covers: [F-PIPE-02] [FS-06-09] the window opens with the generated name, the flags of this run and the picture
#[test]
fn the_after_capture_window_opens_with_the_name_the_flags_and_the_picture() {
    let mut r = rig_with_menu(F::SHOW_AFTER_CAPTURE_WINDOW | F::SAVE_IMAGE_TO_FILE);
    r.capture(1, solid(8, 6));
    assert_eq!(r.task(1).state, TaskState::AwaitingUser(AwaitKind::AfterCapture));
    let d = dialog(&r, 1);
    // 1. The generated name with its extension, the flags as text
    assert_eq!(d["fileName"], "shot.png");
    assert!(d["afterCapture"].as_str().unwrap().contains("SaveImageToFile"));
    // 2. The preview is a picture file the window can load, with its size
    let path = d["image"]["path"].as_str().unwrap().to_owned();
    assert!(r.exists(&path), "{path}");
    assert_eq!(
        (d["image"]["width"].as_u64(), d["image"]["height"].as_u64()),
        (Some(8), Some(6))
    );
    // 3. Nothing ran yet
    assert!(!r.exists("/shots/shot.png"));
}

/// Covers: [F-PIPE-02] [FS-06-09] changed ticks apply to this run only; the next capture shows the settings again
#[test]
fn changed_ticks_apply_to_this_run_only() {
    let mut r = rig_with_menu(F::SHOW_AFTER_CAPTURE_WINDOW | F::SAVE_IMAGE_TO_FILE);
    r.capture(1, solid(8, 8));
    // 1. Swap save for copy and continue: the picture is on the clipboard and no file is written
    r.answer(1, window_answer("shot.png", "CopyImageToClipboard", "None"));
    assert_eq!(r.task(1).state, TaskState::Completed);
    assert!(clipboard_has_image(&r));
    assert!(!r.exists("/shots/shot.png"));
    // 2. The settings were not touched
    assert_eq!(
        r.pipe.settings().flags(),
        F::SHOW_AFTER_CAPTURE_WINDOW | F::SAVE_IMAGE_TO_FILE
    );
    // 3. The next window ticks save again
    r.capture(2, solid(8, 8));
    assert!(
        dialog(&r, 2)["afterCapture"]
            .as_str()
            .unwrap()
            .contains("SaveImageToFile")
    );
}

/// Covers: [F-PIPE-02] [FS-06-02] Continue with a new file name saves under that name; an unchanged name leaves the pattern in charge
#[test]
fn a_new_file_name_is_used_and_an_unchanged_one_leaves_the_pattern() {
    let mut s = settings(F::SHOW_AFTER_CAPTURE_WINDOW | F::SAVE_IMAGE_TO_FILE);
    // A counter pattern shows whether the preview's name used a counter value up
    s.name_pattern = "n%i".to_owned();
    let mut r = rig(s);
    // 1. A typed name wins, and takes the extension of the encoded format
    r.capture(1, solid(8, 8));
    r.answer(1, window_answer("renamed.png", "SaveImageToFile", "None"));
    assert_eq!(r.task(1).file_path.as_deref(), Some("/shots/renamed.png"));
    // 2. The name the window showed is not a typed one: the pattern names the file, with the very counter value the
    //    window showed (looking at a name does not use it up)
    r.capture(2, solid(8, 8));
    let shown = dialog(&r, 2)["fileName"].as_str().unwrap().to_owned();
    r.answer(2, window_answer(&shown, "SaveImageToFile", "None"));
    assert_eq!(
        r.task(2).file_path.as_deref(),
        Some(format!("/shots/{shown}").as_str())
    );
    // 3. The counter moved on once for that file: the next window shows the next value
    r.capture(3, solid(8, 8));
    let next = dialog(&r, 3)["fileName"].as_str().unwrap().to_owned();
    assert_ne!(next, shown);
}

/// Covers: [F-PIPE-02] [FS-06-02] Copy puts the image on the clipboard only: no file
#[test]
fn copy_puts_the_image_on_the_clipboard_only() {
    let mut r = rig_with_menu(F::SHOW_AFTER_CAPTURE_WINDOW | F::SAVE_IMAGE_TO_FILE);
    r.capture(1, solid(8, 8));
    // The Copy button answers with the copy-only flag
    r.answer(1, window_answer("shot.png", "CopyImageToClipboard", "None"));
    assert_eq!(r.task(1).state, TaskState::Completed);
    assert!(clipboard_has_image(&r));
    assert!(!r.exists("/shots/shot.png"));
    assert_eq!(r.task(1).file_path, None);
}

/// Covers: [F-PIPE-02] [FS-06-02] cancelling the window creates no task and removes the preview picture
#[test]
fn cancelling_the_window_drops_the_task_and_its_preview() {
    let mut r = rig_with_menu(F::SHOW_AFTER_CAPTURE_WINDOW | F::SAVE_IMAGE_TO_FILE);
    r.capture(1, solid(8, 8));
    let path = dialog(&r, 1)["image"]["path"].as_str().unwrap().to_owned();
    assert!(r.exists(&path));
    r.answer(1, json!("cancel"));
    // 1. No task, no file
    assert!(gone(&r, 1));
    assert!(!r.exists("/shots/shot.png"));
    // 2. The preview picture left with it
    assert!(!r.exists(&path), "{path} is still there");
}

/// Covers: [F-PIPE-02] [FS-06-02] an answered window removes its preview picture, and the after-upload flags it chose apply to this run
#[test]
fn an_answer_removes_the_preview_and_keeps_the_upload_flags_of_the_run() {
    // The editor pauses the task after the window, so the run's flags can be read while it is alive
    let mut r = rig_with_menu(F::SHOW_AFTER_CAPTURE_WINDOW | F::SAVE_IMAGE_TO_FILE | F::ANNOTATE_IMAGE);
    r.capture(1, solid(8, 8));
    let path = dialog(&r, 1)["image"]["path"].as_str().unwrap().to_owned();
    r.answer(
        1,
        window_answer(
            "shot.png",
            "SaveImageToFile, AnnotateImage",
            "CopyURLToClipboard, OpenURL",
        ),
    );
    assert_eq!(r.task(1).state, TaskState::AwaitingUser(AwaitKind::Editor));
    // 1. The preview is gone once the window is answered
    assert!(!r.exists(&path), "{path} is still there");
    // 2. The after-upload flags are this run's
    let flags = r.pipe.after_upload_for(sx_contracts::ids::TaskId(1)).unwrap();
    assert_eq!(
        flags,
        sx_contracts::flags::AfterUploadTasks::COPY_URL_TO_CLIPBOARD
            | sx_contracts::flags::AfterUploadTasks::OPEN_URL
    );
    // 3. Another capture follows the settings until its own window is answered
    r.capture(2, solid(8, 8));
    assert_eq!(r.pipe.after_upload_for(sx_contracts::ids::TaskId(2)), None);
}

/// Covers: [F-PIPE-01] [FS-06-02] a stop from the task list keeps the record: only cancelling the question drops it
#[test]
fn stopping_a_waiting_task_keeps_its_record() {
    let mut r = rig_with_menu(F::SHOW_QUICK_TASK_MENU | F::SAVE_IMAGE_TO_FILE);
    r.capture(1, solid(8, 8));
    // 1. The user stops the task from the task list while the menu is open
    r.k.dispatch_as(
        sx_contracts::origin::Origin::Control,
        "tasks.stop",
        json!({ "task": 1 }),
    )
    .unwrap();
    r.pump();
    // 2. The record stays as a stopped task
    assert_eq!(r.task(1).state, TaskState::Stopped);
    assert!(!Path::new("/shots/shot.png").exists());
}

/// Covers: [F-PIPE-01] the presets of the settings document keep their order and their dividers; a missing list gives none
#[test]
fn the_presets_of_the_settings_document_keep_their_order_and_dividers() {
    let doc = json!({ "QuickTaskPresets": [
        { "Name": "Save", "AfterCaptureTasks": "SaveImageToFile", "AfterUploadTasks": "None" },
        { "AfterCaptureTasks": "None", "AfterUploadTasks": "None" },
        { "Name": "", "AfterCaptureTasks": "CopyImageToClipboard", "AfterUploadTasks": "CopyURLToClipboard" },
    ] });
    let found = quick_task_presets_of(&doc);
    // 1. Three presets in the stored order; an absent or empty name is no name
    let names: Vec<Option<&str>> = found.iter().map(|p| p.name.as_deref()).collect();
    assert_eq!(names, [Some("Save"), None, None]);
    // 2. The flag texts are kept as stored
    assert_eq!(found[2].after_capture_tasks, "CopyImageToClipboard");
    assert_eq!(found[2].after_upload_tasks, "CopyURLToClipboard");
    // 3. A document without the list, or with something else, gives none
    assert!(quick_task_presets_of(&json!({})).is_empty());
    assert!(quick_task_presets_of(&json!({ "QuickTaskPresets": "x" })).is_empty());
}

/// Covers: [F-PIPE-02] [FS-06-09] the preview's context menu copies the picture: `clipboard.copy_image` puts the file on the clipboard
#[test]
fn the_preview_menu_copies_the_picture_file_to_the_clipboard() {
    let mut r = rig_with_menu(F::SHOW_AFTER_CAPTURE_WINDOW | F::SAVE_IMAGE_TO_FILE);
    r.capture(1, solid(8, 6));
    let path = dialog(&r, 1)["image"]["path"].as_str().unwrap().to_owned();
    // 1. Nothing is on the clipboard before the copy
    assert!(!clipboard_has_image(&r));
    // 2. The menu's request copies the preview file
    r.k.dispatch_as(
        sx_contracts::origin::Origin::Ui,
        "clipboard.copy_image",
        json!({ "filePath": path }),
    )
    .unwrap();
    r.pump();
    assert!(clipboard_has_image(&r));
    // 3. A request without a file is refused, and a file that is gone copies nothing
    let refused = r.k.dispatch_as(
        sx_contracts::origin::Origin::Ui,
        "clipboard.copy_image",
        json!({ "filePath": "" }),
    );
    assert!(refused.is_err());
    let mut other = rig_with_menu(F::SAVE_IMAGE_TO_FILE);
    other
        .k
        .dispatch_as(
            sx_contracts::origin::Origin::Ui,
            "clipboard.copy_image",
            json!({ "filePath": "/gone.png" }),
        )
        .unwrap();
    other.pump();
    assert!(!clipboard_has_image(&other));
}
