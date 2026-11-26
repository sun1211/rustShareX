//! Ported from: `$TS packages/core/test/services/task-actions-service.test.ts` "task menu model" (4 cases) and
//! `history-notification-clipboard.test.ts` (toast availability and click mapping), plus Rust-only edge cases.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sx_contracts::flags::ToastClickAction as A;
use sx_pipeline_plan::{
    TaskItem, TaskItemStatus, TaskMenuContext, TaskMenuNode, TaskStatus, ToastCall, ToastContext,
    available_toast_buttons, build_task_context_menu, can_execute_toast_action, flatten_menu, status_of,
    toast_call,
};

fn info(over: impl FnOnce(&mut TaskItem)) -> TaskItem {
    let mut item = TaskItem {
        status: TaskStatus::Completed,
        url: None,
        shortened_url: None,
        thumbnail_url: None,
        deletion_url: None,
        file_path: None,
        thumbnail_file_path: None,
        error_count: 0,
    };
    over(&mut item);
    item
}

fn ids(selection: &[TaskItemStatus], ctx: &TaskMenuContext) -> Vec<String> {
    let menu = build_task_context_menu(selection, ctx);
    flatten_menu(&menu)
        .iter()
        .filter_map(|node| node.item_id().map(str::to_string))
        .collect()
}

fn has(list: &[String], id: &str) -> bool {
    list.iter().any(|candidate| candidate == id)
}

fn exists_always(_: &str) -> bool {
    true
}

fn exists_never(_: &str) -> bool {
    false
}

/// Covers: [F-TASK-25] [FS-16-05] [FS-19-07]
#[test]
fn lists_only_what_applies_for_a_finished_upload_with_url_file_and_thumbnail() {
    // Ported: $TS task-actions-service.test.ts "[FS-19-07] lists only what applies: a finished upload ..."
    let status = status_of(
        &info(|i| {
            i.file_path = Some("/s/a.png".into());
            i.thumbnail_file_path = Some("/s/a_t.jpg".into());
            i.url = Some("https://x/a.png".into());
            i.shortened_url = Some("https://s/1".into());
            i.thumbnail_url = Some("https://x/t.jpg".into());
            i.deletion_url = Some("https://x/d".into());
        }),
        &exists_always,
    );
    let list = ids(&[status], &TaskMenuContext::default());
    // Every applicable entry is present
    for id in [
        "open-url",
        "open-shortened-url",
        "open-thumbnail-url",
        "open-deletion-url",
        "open-file",
        "open-folder",
        "open-thumbnail-file",
        "copy-url",
        "copy-image",
        "copy-image-dimensions",
        "copy-html-linked-image",
        "copy-markdown-linked-image",
        "copy-file-path",
        "upload",
        "download",
        "edit-image",
        "pin",
        "delete-item",
        "delete-file",
        "delete-remote",
        "analyze-image",
        "lens-search",
        "clear",
    ] {
        assert!(has(&list, id), "{id}");
    }
    // No errors and nothing working: neither entry is listed
    assert!(!has(&list, "show-errors") && !has(&list, "stop"));
}

/// Covers: [F-TASK-25] [FS-16-05]
#[test]
fn a_working_task_offers_stop_a_failed_one_show_errors_and_text_hides_image_entries() {
    // Ported: $TS task-actions-service.test.ts "a working task offers Stop; a failed one offers Show errors; ..."
    let ctx = TaskMenuContext::default();
    let working = status_of(&info(|i| i.status = TaskStatus::Working), &exists_never);
    let failed = status_of(&info(|i| i.error_count = 1), &exists_never);
    assert!(has(&ids(&[working], &ctx), "stop"));
    assert!(has(&ids(&[failed], &ctx), "show-errors"));
    // A text file offers the text copy but no image entries
    let text = status_of(&info(|i| i.file_path = Some("/s/n.txt".into())), &exists_always);
    let list = ids(&[text], &ctx);
    assert_eq!(
        [
            has(&list, "copy-text"),
            has(&list, "edit-image"),
            has(&list, "copy-image")
        ],
        [true, false, false]
    );
}

/// Covers: [F-TASK-25] [FS-16-05]
#[test]
fn combine_needs_two_images_video_and_gif_trim_and_run_action_lists_the_programs() {
    // Ported: $TS task-actions-service.test.ts "combine needs two image files; a video offers trim video, ..."
    let at = |path: &str| status_of(&info(|i| i.file_path = Some(path.into())), &exists_always);
    let ctx = TaskMenuContext::default();
    assert!(!has(&ids(&[at("/a.png")], &ctx), "combine-horizontal"));
    assert!(has(
        &ids(&[at("/a.png"), at("/b.png")], &ctx),
        "combine-horizontal"
    ));
    assert!(has(&ids(&[at("/v.mp4")], &ctx), "trim-video"));
    assert!(has(&ids(&[at("/g.gif")], &ctx), "trim-gif"));
    // Programs are listed by index
    let with_programs = TaskMenuContext {
        action_names: vec!["Paint".into(), "GIMP".into()],
        ..TaskMenuContext::default()
    };
    let runs: Vec<String> = ids(&[at("/a.png")], &with_programs)
        .into_iter()
        .filter(|id| id.starts_with("run-action"))
        .collect();
    assert_eq!(runs, ["run-action:0", "run-action:1"]);
}

/// Covers: [F-TASK-25] [FS-16-05] [FS-19-07]
#[test]
fn later_card_entries_are_disabled_with_a_reason_and_no_selection_gives_only_clear() {
    // Ported: $TS task-actions-service.test.ts "[FS-19-07] entries of later cards are present but disabled ..."
    let status = status_of(&info(|i| i.file_path = Some("/s/a.png".into())), &exists_always);
    let ctx = TaskMenuContext::default().with_pending_actions();
    let menu = build_task_context_menu(&[status], &ctx);
    let flat = flatten_menu(&menu);
    let find = |id: &str| flat.iter().find(|node| node.item_id() == Some(id)).copied();
    assert_eq!(
        find("upload").and_then(TaskMenuNode::disabled_reason),
        Some("not-available-yet")
    );
    assert_eq!(find("open-file").and_then(TaskMenuNode::disabled_reason), None);
    assert_eq!(ids(&[], &TaskMenuContext::default()), ["clear"]);
}

/// Covers: [F-TASK-25]
#[test]
fn status_of_edge_cases_query_strings_folder_dots_and_missing_files() {
    // Edge cases: the URL extension ignores the query, a dot in a folder name is no extension, a missing file is no file
    let url_only = status_of(
        &info(|i| i.url = Some("https://x/a.png?size=2#top".into())),
        &exists_never,
    );
    assert!(url_only.is_file_url && url_only.is_image_url && !url_only.is_file_exist);
    let folder_dot = status_of(&info(|i| i.file_path = Some("/a.b/noext".into())), &exists_always);
    assert!(!folder_dot.is_file_path_valid && !folder_dot.is_file_exist);
    let missing = status_of(&info(|i| i.file_path = Some("/s/a.png".into())), &exists_never);
    assert!(missing.is_file_path_valid && !missing.is_image_file);
    // Empty strings count as absent; Stopping counts as working
    let empty = status_of(
        &info(|i| {
            i.url = Some(String::new());
            i.status = TaskStatus::Stopping;
        }),
        &exists_never,
    );
    assert!(!empty.is_url_exist && empty.is_working);
}

/// Covers: [F-TASK-25]
#[test]
fn custom_formats_shorteners_and_sharing_services_are_literal_entries() {
    // Edge case: user-named entries keep their text and index/id arguments
    let status = status_of(
        &info(|i| {
            i.url = Some("https://x/a.png".into());
            i.file_path = Some("/s/a.png".into());
        }),
        &exists_always,
    );
    let ctx = TaskMenuContext {
        custom_format_names: vec!["Mine".into()],
        shorteners: vec![("bitly".into(), "Bitly".into())],
        sharing_services: vec![("mastodon".into(), "Mastodon".into())],
        ..TaskMenuContext::default()
    };
    let list = ids(&[status], &ctx);
    // Each user-named entry is listed
    for id in ["copy-custom-format:0", "shorten-url:bitly", "share-url:mastodon"] {
        assert!(has(&list, id), "{id}");
    }
}

fn toast(url: Option<&str>, file: Option<&str>, image: bool) -> ToastContext {
    ToastContext {
        url: url.map(str::to_string),
        file_path: file.map(str::to_string),
        is_image_file: image,
    }
}

/// Covers: [F-TASK-13]
#[test]
fn toast_availability_rules_hide_unavailable_buttons() {
    // Ported: $TS history-notification-clipboard.test.ts "availability rules hide unavailable buttons"
    let buttons = [
        A::CopyImageToClipboard,
        A::AnnotateImage,
        A::PinToScreen,
        A::Upload,
    ];
    assert!(available_toast_buttons(&buttons, &toast(None, None, false)).is_empty());
    assert_eq!(
        available_toast_buttons(&buttons, &toast(None, Some("/a.txt"), false)),
        [A::Upload]
    );
    assert_eq!(
        available_toast_buttons(&buttons, &toast(None, Some("/a.png"), true)),
        buttons
    );
    assert!(can_execute_toast_action(
        A::CopyUrl,
        &toast(Some("https://u"), None, false)
    ));
    assert!(can_execute_toast_action(
        A::CopyUrl,
        &toast(None, Some("/a"), false)
    ));
    assert!(!can_execute_toast_action(A::CopyUrl, &toast(None, None, false)));
    // An empty path or URL counts as absent
    assert!(!can_execute_toast_action(
        A::OpenFile,
        &toast(None, Some(""), false)
    ));
    assert!(can_execute_toast_action(
        A::CloseNotification,
        &toast(None, None, false)
    ));
}

/// Covers: [F-TASK-14] [F-TASK-15] [F-TASK-16] [F-TASK-17] [F-TASK-18] [F-TASK-19] [F-TASK-20] [F-TASK-21]
/// [F-TASK-22] [F-TASK-23] [F-TASK-24]
#[test]
fn each_click_action_maps_to_exactly_one_handler_with_its_argument() {
    // Ported: $TS history-notification-clipboard.test.ts "toast action %s runs %s" (it.each)
    let ctx = toast(Some("https://u"), Some("/a/b.png"), true);
    let file = || "/a/b.png".to_string();
    let cases = [
        (A::CloseNotification, ToastCall::Close),
        (A::AnnotateImage, ToastCall::Annotate(file())),
        (A::CopyImageToClipboard, ToastCall::CopyImage(file())),
        (A::CopyFile, ToastCall::CopyFile(file())),
        (A::CopyFilePath, ToastCall::CopyFilePath(file())),
        (A::CopyUrl, ToastCall::CopyText("https://u".into())),
        (A::OpenFile, ToastCall::OpenFile(file())),
        (A::OpenFolder, ToastCall::OpenFolder(file())),
        (A::OpenUrl, ToastCall::OpenUrl("https://u".into())),
        (A::Upload, ToastCall::Upload(file())),
        (A::PinToScreen, ToastCall::Pin(file())),
        (A::DeleteFile, ToastCall::DeleteFile(file())),
    ];
    // Each of the 12 click actions gives its own call
    for (action, expected) in cases {
        assert_eq!(toast_call(action, &ctx), Some(expected), "{action:?}");
    }
}

/// Covers: [F-TASK-18] [F-TASK-21]
#[test]
fn url_actions_fall_back_to_the_file_and_unavailable_actions_do_nothing() {
    // Ported: $TS history-notification-clipboard.test.ts "CopyUrl/OpenUrl fall back to the file; ..."
    let no_url = toast(None, Some("/a/b.png"), true);
    assert_eq!(
        toast_call(A::CopyUrl, &no_url),
        Some(ToastCall::CopyText("/a/b.png".into()))
    );
    assert_eq!(
        toast_call(A::OpenUrl, &no_url),
        Some(ToastCall::OpenFile("/a/b.png".into()))
    );
    // A non-image file cannot be annotated
    assert_eq!(
        toast_call(A::AnnotateImage, &toast(None, Some("/a/b.txt"), false)),
        None
    );
}
