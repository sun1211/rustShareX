//! The after-upload window (S-PIPE-03), ported from `$TS packages/ui-dom/test/upload-windows.test.tsx` (the
//! "after-upload window" cases). Every test names the `$TS` case it ports.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg(feature = "ui")]

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use sx_contracts::ids::TaskId;
use sx_feature_tasks::TASKS_EN;
use sx_feature_tasks::model::{ResultInfo, TaskRecord, TaskState};
use sx_feature_tasks::ui::after_upload::{
    AFTER_UPLOAD_AUTO_CLOSE_SECS, AfterUploadAnswer, AfterUploadState, AfterUploadView, auto_close_due,
    show_after_upload, view_of,
};
use sx_feature_tasks::ui::render::Draw;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// A completed upload of a picture.
fn record(url: &str, file: Option<&str>) -> TaskRecord {
    // A finished upload with a URL, a shortened URL and optionally a saved file
    let mut r = TaskRecord::blank(TaskId(1), "a.png");
    r.state = TaskState::Completed;
    r.file_path = file.map(str::to_owned);
    r.result = ResultInfo {
        url: Some(url.to_owned()),
        shortened_url: Some("https://s/x".to_owned()),
        show_window: true,
        ..ResultInfo::default()
    };
    r
}

struct Rig {
    view: AfterUploadView,
    state: AfterUploadState,
    i18n: I18n,
    theme: Theme,
    answers: Vec<AfterUploadAnswer>,
}

fn harness(mut view: AfterUploadView) -> Harness<'static, Rig> {
    // The picture file does not exist here; the preview itself is covered by the pipeline dialog tests
    view.preview = None;
    let mut i18n = I18n::new();
    // The windows read their texts from the catalogs of the kernel, the shell and the tasks feature
    for (feature, ftl) in [
        ("kernel", KERNEL_EN),
        ("shell", sx_shell::SHELL_EN),
        ("tasks", TASKS_EN),
    ] {
        i18n.add_resource("en", feature, ftl).unwrap();
    }
    let rig = Rig {
        state: AfterUploadState::new(&view),
        view,
        i18n,
        theme: Theme::new(Mode::Dark, Accent::default_accent()),
        answers: Vec::new(),
    };
    Harness::builder()
        .with_size(egui::vec2(760.0, 460.0))
        .with_step_dt(0.01)
        .build_ui_state(
            |ui, rig: &mut Rig| {
                sx_ui_kit::icons::install(ui.ctx());
                sx_ui_kit::fonts::install(ui.ctx());
                let draw = Draw {
                    theme: &rig.theme,
                    i18n: &rig.i18n,
                };
                let answer = show_after_upload(ui, &draw, &rig.view, &mut rig.state);
                rig.answers.extend(answer);
            },
            rig,
        )
}

/// Covers: [F-TASK-30][F-UP-38][S-PIPE-03] the rows keep the original's order, built-in ones only when they have text
#[test]
fn rows_follow_the_original_order_and_skip_empty_formats() {
    // Scenario: an image URL with a short URL, no thumbnail, a local file ($TS upload-windows.ts: a row stays when
    // `(isImageUrl || !imageOnly) && value !== ""`)
    let v = view_of(&record("https://i/a.png", Some("/s/a.png")));
    let ids: Vec<&str> = v.rows.iter().map(|r| r.id.as_str()).collect();
    // The Linked rows keep their markup around an empty `$thumbnailurl`, so they stay; only `thumbnailUrl` has no text
    assert_eq!(
        ids,
        [
            "url",
            "forumImage",
            "htmlImage",
            "wikiImage",
            "shortUrl",
            "forumLinkedImage",
            "htmlLinkedImage",
            "wikiLinkedImage",
            "filePath",
            "fileUri"
        ]
    );
    assert_eq!(v.rows[2].value, "<img src=\"https://i/a.png\">");
    // Boundary: an empty thumbnail URL fills the Linked patterns with nothing, it does not hide them
    assert_eq!(v.rows[5].value, "[url=https://i/a.png][img][/img][/url]");
    assert_eq!(v.rows[6].value, "<a href=\"https://i/a.png\"><img src=\"\"></a>");
    assert_eq!(v.rows[7].value, "[https://i/a.png ]");
    assert_eq!(v.rows[9].value, "file:///s/a.png");
}

/// Covers: [F-TASK-30][F-UP-38][S-PIPE-03] a format with text is listed, so a thumbnail URL adds its own row in place
#[test]
fn a_thumbnail_url_adds_its_row_and_fills_the_linked_formats() {
    // Scenario: the same upload with a thumbnail URL ($TS upload-windows.test.ts, the `LinkFormatEnum` order case)
    let mut r = record("https://i/a.png", Some("/s/a.png"));
    r.result.thumbnail_url = Some("https://i/t.png".to_owned());
    let v = view_of(&r);
    let ids: Vec<&str> = v.rows.iter().map(|r| r.id.as_str()).collect();
    // `thumbnailUrl` sits between the Linked rows and the local ones, as in `LinkFormatEnum`
    assert_eq!(
        ids,
        [
            "url",
            "forumImage",
            "htmlImage",
            "wikiImage",
            "shortUrl",
            "forumLinkedImage",
            "htmlLinkedImage",
            "wikiLinkedImage",
            "thumbnailUrl",
            "filePath",
            "fileUri"
        ]
    );
    assert_eq!(
        v.rows[5].value,
        "[url=https://i/a.png][img]https://i/t.png[/img][/url]"
    );
    assert_eq!(
        v.rows[6].value,
        "<a href=\"https://i/a.png\"><img src=\"https://i/t.png\"></a>"
    );
    assert_eq!(v.rows[7].value, "[https://i/a.png https://i/t.png]");
    assert_eq!(v.rows[8].value, "https://i/t.png");
}

/// Covers: [F-TASK-30][S-PIPE-03] a non-image URL lists only the link formats
#[test]
fn a_non_image_url_lists_only_link_formats() {
    let v = view_of(&record("https://i/a.zip", None));
    let ids: Vec<&str> = v.rows.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, ["url", "shortUrl"]);
    // Edge: no file means the file actions do not apply
    assert!(v.can_open_link && !v.can_open_file && !v.can_open_folder && !v.can_copy_image);
}

/// Covers: [F-TASK-30][S-PIPE-03] the buttons apply by what the task has; a text upload has no preview
#[test]
fn buttons_follow_what_the_task_has() {
    let v = view_of(&record("https://i/a.png", Some("/s/a.png")));
    assert!(v.can_open_link && v.can_open_file && v.can_open_folder && v.can_copy_image);
    assert_eq!(v.result_text, "https://i/a.png");
    // Edge: a task without URL shows its file name as the header
    let mut none = record("", None);
    none.result.url = None;
    let v = view_of(&none);
    assert_eq!(v.result_text, "a.png");
    assert!(!v.can_open_link);
}

/// Covers: [F-TASK-30][S-PIPE-03] the copy button copies the selected row; the first row is selected at once
#[test]
fn the_copy_button_copies_the_selected_row() {
    // Copy sends the format that is selected on opening
    let mut h = harness(view_of(&record("https://i/a.png", Some("/s/a.png"))));
    h.run();
    h.get_by_label("Copy selected format").click();
    h.run();
    assert_eq!(
        h.state().answers,
        [AfterUploadAnswer::Copy("https://i/a.png".to_owned())]
    );
}

/// Covers: [F-TASK-30][S-PIPE-03] clicking a row selects it; Enter copies it
#[test]
fn a_clicked_row_is_selected_and_enter_copies_it() {
    // A click selects the row, Enter then copies that row's format
    let mut h = harness(view_of(&record("https://i/a.png", Some("/s/a.png"))));
    h.run();
    h.get_by_label_contains("Full Image as HTML").click();
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    assert_eq!(
        h.state().answers,
        [AfterUploadAnswer::Copy(
            "<img src=\"https://i/a.png\">".to_owned()
        )]
    );
}

/// Covers: [F-TASK-30][S-PIPE-03] the action buttons answer their task action; Close and Esc close
#[test]
fn actions_and_close_answer() {
    // The buttons answer in the order they are clicked, then Esc closes too
    let mut h = harness(view_of(&record("https://i/a.png", Some("/s/a.png"))));
    h.run();
    h.get_by_label("Open link").click();
    h.run();
    h.get_by_label("Open containing folder").click();
    h.run();
    h.get_by_label("Close").click();
    h.run();
    assert_eq!(
        h.state().answers,
        [
            AfterUploadAnswer::Action("open-url"),
            AfterUploadAnswer::Action("open-folder"),
            AfterUploadAnswer::Close
        ]
    );
    h.key_press(egui::Key::Escape);
    h.run();
    assert_eq!(h.state().answers.last(), Some(&AfterUploadAnswer::Close));
}

/// Covers: [F-TASK-30][S-PIPE-03] a task without a file shows the empty preview and disabled file buttons
#[test]
fn a_task_without_a_file_shows_the_empty_preview() {
    let mut h = harness(view_of(&record("https://i/a.zip", None)));
    h.run();
    assert!(h.query_by_label("No image preview available").is_some());
    assert!(h.get_by_label("Open file").accesskit_node().is_disabled());
}

/// Covers: [S-PIPE-03][F-TASK-27] the window closes by itself 60 s after it opened, only when the task asks (`AutoCloseAfterUploadForm`)
/// Ported: `$TS` `upload-windows-service.test.ts` "autoClose follows the task's AutoCloseAfterUploadForm" and
/// `upload-windows.test.tsx` "closes by itself after 60 s only with AutoCloseAfterUploadForm" (Original: `_closeTimer`).
#[test]
fn the_window_closes_itself_after_a_minute_only_when_the_task_asks() {
    // 1. The view carries what the task's settings said
    let mut asked = record("https://i/a.png", None);
    asked.result.auto_close_window = true;
    assert!(view_of(&asked).auto_close);
    assert!(!view_of(&record("https://i/a.png", None)).auto_close);
    // 2. The minute is 60 s; the check is by the second the window has been open
    assert_eq!(AFTER_UPLOAD_AUTO_CLOSE_SECS, 60.0);
    // One row per (task asks, seconds open) with what the window does: a boundary on each side of the minute
    for (asks, open_for, due) in [
        (true, 0.0, false),
        (true, 59.0, false),
        (true, 59.99, false),
        (true, 60.0, true),
        (true, 3600.0, true),
        (false, 60.0, false),
        (false, 3600.0, false),
    ] {
        assert_eq!(
            auto_close_due(asks, open_for),
            due,
            "asks={asks} open_for={open_for}"
        );
    }
}
