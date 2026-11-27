//! Port of `$TS` `task-toast-actions.test.ts` (plan B-15, card R5-19): the completion toast text and its click
//! actions. The toast's tree and pointer are not reachable over the control channel (B-30 windows follow-up) and the
//! completion toast needs uploads (B-33), so every case is `#[ignore]`d with its owner.
#![cfg(feature = "e2e")]
#![allow(clippy::panic)]

/// Covers: [F-TASK-07][FS-07-09] the toast text is BalloonTipContentFormat applied to the result
#[test]
#[ignore = "needs uploads: B-33 (mock host); toast tree: B-30"]
fn the_toast_text_is_balloon_tip_content_format_applied_to_the_result() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-TASK-11] an informational tip is a toast with the default title
#[test]
#[ignore = "the toast viewport exposes no widget tree: B-30 (windows follow-up)"]
fn an_informational_tip_is_a_toast_with_the_default_title() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-TASK-13] CloseNotification closes the toast
#[test]
#[ignore = "the toast click cannot be driven over the control channel: B-30 (windows follow-up)"]
fn close_notification_closes_the_toast() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-TASK-14] AnnotateImage opens the file in the editor
#[test]
#[ignore = "the toast click: B-30; the editor window: B-22"]
fn annotate_image_opens_the_file_in_the_editor() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-TASK-15] CopyImageToClipboard puts the picture on the clipboard
#[test]
#[ignore = "the toast click cannot be driven over the control channel: B-30 (windows follow-up)"]
fn copy_image_to_clipboard_puts_the_picture_on_the_clipboard() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-TASK-16] CopyFile puts the file on the clipboard
#[test]
#[ignore = "the toast click cannot be driven over the control channel: B-30 (windows follow-up)"]
fn copy_file_puts_the_file_on_the_clipboard() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-TASK-17] CopyFilePath copies the path as text
#[test]
#[ignore = "the toast click cannot be driven over the control channel: B-30 (windows follow-up)"]
fn copy_file_path_copies_the_path_as_text() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-TASK-18] CopyUrl copies the link
#[test]
#[ignore = "needs an uploaded link: B-33; the toast click: B-30"]
fn copy_url_copies_the_link() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-TASK-19] OpenFile opens the file with the system
#[test]
#[ignore = "the toast click cannot be driven over the control channel: B-30 (windows follow-up)"]
fn open_file_opens_the_file_with_the_system() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-TASK-20] OpenFolder reveals the file in its folder
#[test]
#[ignore = "the toast click cannot be driven over the control channel: B-30 (windows follow-up)"]
fn open_folder_reveals_the_file_in_its_folder() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-TASK-21] OpenUrl opens the link in the browser
#[test]
#[ignore = "needs an uploaded link: B-33; the toast click: B-30"]
fn open_url_opens_the_link_in_the_browser() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-TASK-22] Upload queues a new upload task for the file
#[test]
#[ignore = "needs uploads: B-33 (mock host); the toast click: B-30"]
fn upload_queues_a_new_upload_task_for_the_file() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-TASK-23] PinToScreen opens a pin window with the picture
#[test]
#[ignore = "the pin window is not built yet: B-27; the toast click: B-30"]
fn pin_to_screen_opens_a_pin_window_with_the_picture() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-TASK-24] DeleteFile asks first and deletes the file when confirmed
#[test]
#[ignore = "the toast click: B-30; the confirmation question is not asked by the pipeline: B-14 follow-up"]
fn delete_file_asks_first_and_deletes_the_file_when_confirmed() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [FS-16-02] a second toast replaces the first and its buttons show on hover
#[test]
#[ignore = "the toast hover cannot be driven over the control channel: B-30 (windows follow-up)"]
fn a_second_toast_replaces_the_first_and_its_buttons_show_on_hover() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [FS-16-03] a text-only tip offers no file buttons, and a non-image file offers no image actions
#[test]
#[ignore = "the toast viewport exposes no widget tree: B-30 (windows follow-up)"]
fn a_text_only_tip_offers_no_file_buttons_and_a_non_image_file_offers_no_image_actions() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [FS-16-01] ToastWindowAutoHide closes the toast when a new capture starts
#[test]
#[ignore = "needs the toast window to observe the capture start: B-30 (windows follow-up)"]
fn toast_window_auto_hide_closes_the_toast_when_a_new_capture_starts() {
    panic!("not ported yet: see the ignore reason");
}
