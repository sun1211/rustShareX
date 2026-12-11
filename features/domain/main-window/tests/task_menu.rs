//! Ported from: `$TS packages/core/test/services/task-actions-service.test.ts`, the "task menu model" cases
//! (`statusOf`, `buildTaskContextMenu`): which entries the context menu of the thumbnail grid lists for a selection.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sx_feature_main_window::task_menu::{
    TaskFacts, TaskItemStatus, TaskMenuContext, TaskMenuEntry, UNAVAILABLE_ACTIONS, build_task_context_menu,
    flatten_ids, status_of,
};

/// The status of a task whose files all exist.
fn status(facts: &TaskFacts) -> TaskItemStatus {
    status_of(facts, &|_| true)
}

/// A completed task with these local files.
fn file_task(path: &str) -> TaskFacts {
    TaskFacts {
        file_path: Some(path.to_owned()),
        status: "Completed".to_owned(),
        ..TaskFacts::default()
    }
}

/// The ids of the menu for `selection`, depth first.
fn ids(selection: &[TaskItemStatus], ctx: &TaskMenuContext) -> Vec<String> {
    flatten_ids(&build_task_context_menu(selection, ctx))
}

/// Covers: [F-TASK-25][FS-16-05][FS-19-07]
/// Ports: `$TS` "lists only what applies: a finished upload with URL, file and thumbnail"
#[test]
fn a_finished_upload_lists_every_applicable_entry_and_neither_stop_nor_show_errors() {
    let task = TaskFacts {
        file_path: Some("/s/a.png".to_owned()),
        thumbnail_path: Some("/s/a_t.jpg".to_owned()),
        url: Some("https://x/a.png".to_owned()),
        shortened_url: Some("https://s/1".to_owned()),
        thumbnail_url: Some("https://x/t.jpg".to_owned()),
        deletion_url: Some("https://x/d".to_owned()),
        status: "Completed".to_owned(),
        error_count: 0,
    };
    let listed = ids(&[status(&task)], &TaskMenuContext::default());
    // Every entry that applies to a file with all four URLs and a thumbnail, in the order of the `$TS` model
    assert_eq!(
        listed,
        [
            "open-url",
            "open-shortened-url",
            "open-thumbnail-url",
            "open-deletion-url",
            "open-file",
            "open-folder",
            "open-thumbnail-file",
            "copy-url",
            "copy-shortened-url",
            "copy-thumbnail-url",
            "copy-deletion-url",
            "copy-file",
            "copy-image",
            "copy-image-dimensions",
            "copy-thumbnail-file",
            "copy-thumbnail-image",
            "copy-html-link",
            "copy-html-image",
            "copy-html-linked-image",
            "copy-forum-link",
            "copy-forum-image",
            "copy-forum-linked-image",
            "copy-markdown-link",
            "copy-markdown-image",
            "copy-markdown-linked-image",
            "copy-file-path",
            "copy-file-name",
            "copy-file-name-ext",
            "copy-folder",
            "upload",
            "download",
            "edit-image",
            "resize-image",
            "beautify-image",
            "add-effects",
            "pin",
            "delete-item",
            "delete-file",
            "delete-remote",
            "analyze-image",
            "lens-search",
            "bing-search",
            "show-qr",
            "ocr",
            "show-response",
            "clear",
        ]
    );
}

/// Covers: [F-TASK-25][FS-16-05]
/// Ports: `$TS` "a working task offers Stop; a failed one offers Show errors; a text-only result hides image entries"
#[test]
fn a_working_task_offers_stop_a_failed_one_show_errors_and_a_text_file_hides_the_image_entries() {
    let working = TaskFacts {
        status: "Working".to_owned(),
        ..TaskFacts::default()
    };
    let failed = TaskFacts {
        status: "Failed".to_owned(),
        error_count: 1,
        ..TaskFacts::default()
    };
    let none = status_of(&working, &|_| false);
    let with_errors = status_of(&failed, &|_| false);
    let ctx = TaskMenuContext::default();
    // Stop only for the working task, Show errors only for the failed one
    let working_ids = ids(&[none], &ctx);
    let failed_ids = ids(&[with_errors], &ctx);
    assert!(working_ids.contains(&"stop".to_owned()), "{working_ids:?}");
    assert!(
        !working_ids.contains(&"show-errors".to_owned()),
        "{working_ids:?}"
    );
    assert!(failed_ids.contains(&"show-errors".to_owned()), "{failed_ids:?}");
    assert!(!failed_ids.contains(&"stop".to_owned()), "{failed_ids:?}");
    // A text file offers Copy text and no image entry
    let text = ids(&[status(&file_task("/s/n.txt"))], &ctx);
    assert_eq!(
        (
            text.contains(&"copy-text".to_owned()),
            text.contains(&"edit-image".to_owned()),
            text.contains(&"copy-image".to_owned())
        ),
        (true, false, false)
    );
}

/// Covers: [F-TASK-25][FS-16-05]
/// Ports: `$TS` "combine needs two image files; a video offers trim video, a GIF trim GIF; Run action lists the programs"
#[test]
fn combine_needs_two_image_files_a_video_offers_trim_video_a_gif_trim_gif_and_run_action_lists_the_programs()
{
    let ctx = TaskMenuContext::default();
    let image = |path: &str| status(&file_task(path));
    let has = |selection: &[TaskItemStatus], id: &str| ids(selection, &ctx).contains(&id.to_owned());
    // One image cannot be combined, two can
    assert!(!has(&[image("/a.png")], "combine-horizontal"));
    assert!(has(&[image("/a.png"), image("/b.png")], "combine-horizontal"));
    // A video offers Trim video, an animated GIF Trim GIF
    assert!(has(&[image("/v.mp4")], "trim-video"));
    assert!(!has(&[image("/v.mp4")], "trim-gif"));
    assert!(has(&[image("/g.gif")], "trim-gif"));
    // Run action lists the configured programs by index
    let with_programs = TaskMenuContext {
        action_names: vec!["Paint".to_owned(), "GIMP".to_owned()],
        ..TaskMenuContext::default()
    };
    let run: Vec<String> = ids(&[image("/a.png")], &with_programs)
        .into_iter()
        .filter(|id| id.starts_with("run-action"))
        .collect();
    assert_eq!(run, ["run-action:0", "run-action:1"]);
    // The program names are text as they are, not label keys
    let menu = build_task_context_menu(&[image("/a.png")], &with_programs);
    let submenu = menu.iter().find(|n| n.id() == "run-action").unwrap();
    // Run action must be a submenu, not an item
    let TaskMenuEntry::Submenu { items, .. } = submenu else {
        panic!("Run action is a submenu");
    };
    assert_eq!(
        items,
        &[
            TaskMenuEntry::Item {
                id: "run-action:0".to_owned(),
                label: "Paint".to_owned(),
                disabled: false,
                literal: true
            },
            TaskMenuEntry::Item {
                id: "run-action:1".to_owned(),
                label: "GIMP".to_owned(),
                disabled: false,
                literal: true
            },
        ]
    );
}

/// Covers: [F-TASK-25][FS-16-05][FS-19-07]
/// Ports: `$TS` "entries of later cards are present but disabled with a reason; no selection gives only Clear"
#[test]
fn unavailable_entries_are_listed_but_disabled_and_no_selection_gives_only_clear() {
    let ctx = TaskMenuContext {
        unavailable: UNAVAILABLE_ACTIONS.iter().map(|a| (*a).to_owned()).collect(),
        ..TaskMenuContext::default()
    };
    let menu = build_task_context_menu(&[status(&file_task("/s/a.png"))], &ctx);
    // Upload is in the unavailable list: listed, disabled
    let disabled_of = |id: &str| {
        let mut found = None;
        // Depth first over the entries and the submenus
        let mut stack: Vec<&TaskMenuEntry> = menu.iter().collect();
        // Keep going until every entry was looked at
        while let Some(entry) = stack.pop() {
            // The wanted item reports its flag, a submenu adds its entries, the rest carries nothing
            match entry {
                TaskMenuEntry::Item { id: i, disabled, .. } if i == id => found = Some(*disabled),
                TaskMenuEntry::Submenu { items, .. } => stack.extend(items.iter()),
                TaskMenuEntry::Item { .. } | TaskMenuEntry::Separator { .. } => {}
            }
        }
        found
    };
    assert_eq!(disabled_of("upload"), Some(true));
    // Open file is not in the list: listed, enabled
    assert_eq!(disabled_of("open-file"), Some(false));
    // No selection: the background menu is Clear alone, enabled
    assert_eq!(
        build_task_context_menu(&[], &ctx),
        [TaskMenuEntry::Item {
            id: "clear".to_owned(),
            label: "taskMenu.clear".to_owned(),
            disabled: false,
            literal: false
        }]
    );
}

/// Covers: [F-TASK-25][F-TASK-27][S-DEST-05]
/// Ports: `$TS` `buildTaskContextMenu`: Show response is listed for a task with a URL or with errors, and runs (the window exists)
#[test]
fn show_response_is_listed_and_enabled_for_a_task_with_a_url_and_for_one_with_errors() {
    // The unavailable list the app draws its menu with
    let ctx = TaskMenuContext {
        unavailable: UNAVAILABLE_ACTIONS.iter().map(|a| (*a).to_owned()).collect(),
        ..TaskMenuContext::default()
    };
    // The task of a custom uploader answered with a link, and one that failed
    let with_url = TaskFacts {
        url: Some("https://x/a.png".to_owned()),
        status: "Completed".to_owned(),
        ..TaskFacts::default()
    };
    let failed = TaskFacts {
        status: "Failed".to_owned(),
        error_count: 1,
        ..TaskFacts::default()
    };
    // Each is listed and enabled
    for task in [with_url, failed] {
        let menu = build_task_context_menu(&[status(&task)], &ctx);
        // The flag of the Show response entry, whichever other entry comes first
        let entry = menu.iter().find_map(|e| match e {
            TaskMenuEntry::Item { id, disabled, .. } if id == "show-response" => Some(*disabled),
            TaskMenuEntry::Item { .. } | TaskMenuEntry::Submenu { .. } | TaskMenuEntry::Separator { .. } => {
                None
            }
        });
        assert_eq!(entry, Some(false), "{task:?}");
    }
}

/// Covers: [F-TASK-25][FS-16-05]
/// Ports: `$TS` `statusOf` (a file without an extension is no file; a URL query is not part of the extension)
#[test]
fn a_path_without_an_extension_is_no_file_and_a_url_query_is_not_part_of_the_extension() {
    let no_extension = TaskFacts {
        file_path: Some("/s/README".to_owned()),
        ..TaskFacts::default()
    };
    let status_no_ext = status_of(&no_extension, &|_| true);
    // Without an extension the path is not valid, so no file entry applies
    assert_eq!(
        (status_no_ext.is_file_path_valid, status_no_ext.is_file_exist),
        (false, false)
    );
    let image_url = TaskFacts {
        url: Some("https://x/a.png?size=large#top".to_owned()),
        ..TaskFacts::default()
    };
    let status_url = status_of(&image_url, &|_| false);
    // The query and the fragment are cut off, so the URL ends in `.png`
    assert_eq!((status_url.is_file_url, status_url.is_image_url), (true, true));
    // A file that does not exist offers no file entry even with a valid path
    let missing = status_of(&file_task("/s/gone.png"), &|_| false);
    assert_eq!(
        (
            missing.is_file_path_valid,
            missing.is_file_exist,
            missing.is_image_file
        ),
        (true, false, false)
    );
}
