//! Ported from: `$TS packages/core/test/features/tools/actions-toolbar.test.ts` (toolbar and quick-task editor rules).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sx_contracts::flags::{AfterCaptureTasks as C, AfterUploadTasks as U};
use sx_contracts::jobs::JobKind;
use sx_menu_model::{
    QUICK_TASK_CAPTURE_CHOICES, QuickTask, add_toolbar_job, build_quick_task, job_title, move_quick_task,
    move_toolbar_job, quick_task_row_title, quick_task_summary, remove_quick_task, remove_toolbar_job,
    replace_quick_task, toolbar_add_choices, toolbar_job_choices, toolbar_row_label,
};

fn list() -> Vec<String> {
    ["a", "b", "c"].iter().map(|s| (*s).to_owned()).collect()
}

/// Covers: [F-UI-15][FS-19]
#[test]
fn job_titles_are_readable() {
    // Ported: "makes readable job titles" (camel case, acronyms)
    let titles: Vec<String> = [
        "RectangleRegion",
        "ScreenRecorderGIF",
        "QRCodeDecodeFromScreen",
        "OCR",
        "FileUpload",
    ]
    .iter()
    .map(|j| job_title(j))
    .collect();
    assert_eq!(
        titles,
        [
            "Rectangle region",
            "Screen recorder GIF",
            "QR code decode from screen",
            "OCR",
            "File upload"
        ]
    );
    // Edge: empty input, digits, and acronym words inside a title
    assert_eq!(job_title(""), "");
    assert_eq!(job_title("UploadURL"), "Upload URL");
    assert_eq!(job_title("Pin2Screen"), "Pin2 screen");
}

/// Covers: [F-UI-15][FS-19]
#[test]
fn the_add_menu_starts_with_the_separator_and_omits_none_and_exit() {
    // Ported: "the Add menu starts with the separator and lists the jobs but not None or Exit"
    let choices = toolbar_add_choices();
    assert_eq!(
        (choices[0].job, choices[0].label.as_str()),
        (JobKind::None, "Separator")
    );
    assert!(!choices.iter().any(|c| c.job == JobKind::ExitShareX));
    assert!(toolbar_job_choices().contains(&JobKind::RectangleRegion));
    assert!(!toolbar_job_choices().contains(&JobKind::None));
    assert!(!toolbar_job_choices().contains(&JobKind::DisableHotkeys));
}

/// Covers: [F-UI-15][FS-19]
#[test]
fn toolbar_edits_add_after_the_selection_remove_and_move_within_the_list() {
    // Ported: "adds after the selection, removes, and moves without leaving the list"
    assert_eq!(add_toolbar_job(&list(), "x", Some(0)), ["a", "x", "b", "c"]);
    assert_eq!(add_toolbar_job(&list(), "x", None), ["a", "b", "c", "x"]);
    assert_eq!(add_toolbar_job(&list(), "x", Some(9)), ["a", "b", "c", "x"]);
    assert_eq!(remove_toolbar_job(&list(), 1), ["a", "c"]);
    assert_eq!(remove_toolbar_job(&list(), 5), list());
    assert_eq!(move_toolbar_job(&list(), 2, -1), ["a", "c", "b"]);
    assert_eq!(move_toolbar_job(&list(), 0, -1), list());
    // Edge: moving the last row down and a negative index change nothing
    assert_eq!(move_toolbar_job(&list(), 2, 1), list());
    assert_eq!(move_toolbar_job(&list(), -1, 1), list());
    assert_eq!(toolbar_row_label("None"), "Separator");
    assert_eq!(toolbar_row_label("PrintScreen"), "Print screen");
}

/// Covers: [F-PIPE-01][FS-19]
#[test]
fn a_quick_task_is_built_from_the_form() {
    // Ported: "builds an item from the form: a blank name is left out, no tasks mean None"
    let named = build_quick_task(
        " Mine ",
        C::SAVE_IMAGE_TO_FILE | C::UPLOAD_IMAGE_TO_HOST,
        U::COPY_URL_TO_CLIPBOARD,
    );
    assert_eq!(named.name.as_deref(), Some("Mine"));
    assert_eq!(
        quick_task_summary(&named),
        "Save image to file, Upload image to host • After upload: Copy URL to clipboard"
    );
    let unnamed = build_quick_task("", C::SAVE_IMAGE_TO_FILE, U::empty());
    assert_eq!(unnamed.name, None);
    assert_eq!(quick_task_summary(&unnamed), "Save image to file");
    let empty = build_quick_task("x", C::empty(), U::empty());
    assert_eq!(
        (empty.after_capture, empty.after_upload),
        (C::empty(), U::empty())
    );
    assert_eq!(
        (
            quick_task_summary(&empty).as_str(),
            quick_task_row_title(&empty).as_str()
        ),
        ("Separator", "Separator")
    );
    assert_eq!(quick_task_row_title(&named), "Mine");
    // Edge: an unnamed task is labelled by its after-capture names
    assert_eq!(quick_task_row_title(&unnamed), "SaveImageToFile");
}

/// Covers: [F-PIPE-01][FS-19]
#[test]
fn quick_tasks_are_replaced_moved_and_removed() {
    // Ported: "replaces, moves and removes items"
    let a: QuickTask = build_quick_task("a", C::SAVE_IMAGE_TO_FILE, U::empty());
    let b: QuickTask = build_quick_task("b", C::COPY_IMAGE_TO_CLIPBOARD, U::empty());
    assert_eq!(
        replace_quick_task(&[a.clone(), b.clone()], 1, a.clone()),
        [a.clone(), a.clone()]
    );
    assert_eq!(
        replace_quick_task(std::slice::from_ref(&a), -1, b.clone()),
        [a.clone(), b.clone()]
    );
    assert_eq!(
        move_quick_task(&[a.clone(), b.clone()], 1, -1),
        [b.clone(), a.clone()]
    );
    assert_eq!(remove_quick_task(&[a.clone(), b.clone()], 0), [b]);
    assert_eq!(remove_quick_task(std::slice::from_ref(&a), 3), [a]);
}

/// Covers: [F-PIPE-01]
#[test]
fn the_quick_task_choices_leave_out_the_menu_and_window_flags() {
    // The menu itself and a second window are not allowed inside a quick task
    assert!(!QUICK_TASK_CAPTURE_CHOICES.contains(&C::SHOW_QUICK_TASK_MENU));
    assert!(!QUICK_TASK_CAPTURE_CHOICES.contains(&C::SHOW_AFTER_CAPTURE_WINDOW));
    assert_eq!(QUICK_TASK_CAPTURE_CHOICES.len(), 20);
}
