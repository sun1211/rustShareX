//! Port of `$TS` `apps/desktop/e2e/cov-d-dialogs.test.ts` (S-COM-01, S-COM-02, S-COM-05, S-NEW-10, S-DEST-03/04, S-UPL-01,
//! S-PIPE-03): the generic dialogs, the server trust text, the email and YouTube fields and the upload previews.
//! The generic dialogs need a control hook that opens a prompt with a payload; the others need windows of later steps.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

/// Covers: [S-COM-01][F-COM-01] shows the tile of the requested icon kind and none for a plain message
#[test]
#[ignore = "needs a control hook that opens a prompt with a payload (`ui.askPrompt`): B-19 follow-up"]
fn shows_the_tile_of_the_requested_icon_kind_and_none_for_a_plain_message() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-COM-02][F-COM-02] shows the message above the field; Cancel answers nothing and closes the dialog
#[test]
#[ignore = "needs a control hook that opens a prompt with a payload (`ui.askPrompt`): B-19 follow-up"]
fn shows_the_message_above_the_field_cancel_answers_nothing_and_closes_the_dialog() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-COM-02][F-COM-02] without a message no message line is rendered
#[test]
#[ignore = "needs a control hook that opens a prompt with a payload (`ui.askPrompt`): B-19 follow-up"]
fn without_a_message_no_message_line_is_rendered() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-COM-05][F-COM-05] lists one button per option (selectbox-<id>) and an option answers and closes
#[test]
#[ignore = "needs a control hook that opens a prompt with a payload (`ui.askPrompt`): B-19 follow-up"]
fn lists_one_button_per_option_selectbox_id_and_an_option_answers_and_closes() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-NEW-10][F-DST-022] a first connection asks to compare the fingerprint; a changed identity warns about interception
#[test]
#[ignore = "needs the server trust window (S-NEW-10): B-30"]
fn a_first_connection_asks_to_compare_the_fingerprint_a_changed_identity_warns_about_interception() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-DEST-03][S-DEST-04][F-DST-020] the email message field starts with the default body, is editable, and Send needs a recipient
#[test]
#[ignore = "needs the email upload window (S-DEST-03): B-30"]
fn the_email_message_field_starts_with_the_default_body_is_editable_and_send_needs_a_recipient() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-DEST-03][S-DEST-04][F-DST-020] the YouTube description field starts with the default text and keeps what is typed
#[test]
#[ignore = "needs the YouTube upload window (S-DEST-04): B-30"]
fn the_youtube_description_field_starts_with_the_default_text_and_keeps_what_is_typed() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-UPL-01][F-UP-07] a file list shows every path in the files preview
#[test]
#[ignore = "needs the clipboard upload window (S-UPL-01): B-30"]
fn a_file_list_shows_every_path_in_the_files_preview() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-UPL-01][F-UP-07] a clipboard picture is previewed in the image surface
#[test]
#[ignore = "needs the clipboard upload window (S-UPL-01): B-30"]
fn a_clipboard_picture_is_previewed_in_the_image_surface() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-PIPE-03][F-UP-31] shows the uploaded picture in the preview pane
#[test]
#[ignore = "needs the after-upload window (S-PIPE-03): B-30"]
fn shows_the_uploaded_picture_in_the_preview_pane() {
    panic!("not ported yet: see the ignore reason");
}
