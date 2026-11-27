//! Port of `$TS` `task-actions.test.ts` (plan B-15, card R5-19): the task tile's open and copy actions and the
//! thumbnail click actions. The tiles need finished uploads (B-33) and the task context menu (B-34 for history
//! hand-off), so every case is `#[ignore]`d with its owner.
#![cfg(feature = "e2e")]
#![allow(clippy::panic)]

/// Covers: [F-TASK-25] Open ▸ each URL variant, the file, its folder and the thumbnail file
#[test]
#[ignore = "needs uploaded tasks: B-33 (mock host)"]
fn open_each_url_variant_the_file_its_folder_and_the_thumbnail_file() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-TASK-25] Enter opens the shortened link first (default open)
#[test]
#[ignore = "needs uploaded tasks: B-33 (mock host)"]
fn enter_opens_the_shortened_link_first() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-TASK-26][FS-16-05] Copy ▸ the URLs, the file names and the dimensions
#[test]
#[ignore = "needs uploaded tasks: B-33 (mock host)"]
fn copy_the_urls_the_file_names_and_the_dimensions() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-TASK-26][FS-16-05] Copy ▸ HTML, forum and Markdown forms of the link, the image and the linked image
#[test]
#[ignore = "needs uploaded tasks: B-33 (mock host)"]
fn copy_html_forum_and_markdown_forms_of_the_link_the_image_and_the_linked_image() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-TASK-26][FS-16-05] the copy shortcut copies the shortened link (default copy)
#[test]
#[ignore = "needs uploaded tasks: B-33 (mock host)"]
fn the_copy_shortcut_copies_the_shortened_link() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [FS-16-05] copying with several tasks selected joins one line per task
#[test]
#[ignore = "needs uploaded tasks: B-33 (mock host)"]
fn copying_with_several_tasks_selected_joins_one_line_per_task() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [FS-16-04] each ThumbnailClickAction acts on a click of the tile
#[test]
#[ignore = "needs finished tasks with a link and the tile click: B-33 (mock host), B-30"]
fn each_thumbnail_click_action_acts_on_a_click_of_the_tile() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [FS-16-04] Select only selects: no window and no shell call
#[test]
#[ignore = "needs finished tasks: B-33 (mock host)"]
fn select_only_selects_no_window_and_no_shell_call() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [FS-16-04] ShowMostRecentTaskFirst puts the newest tile first
#[test]
#[ignore = "needs finished tasks: B-33 (mock host)"]
fn show_most_recent_task_first_puts_the_newest_tile_first() {
    panic!("not ported yet: see the ignore reason");
}
