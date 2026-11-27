//! Port of `$TS` `apps/desktop/e2e/common-windows.test.ts` (S-COM-07, S-REC-03, S-COM-02, S-COM-03): print options and preview,
//! the screen recording options and the input / output box of a custom uploader.
//! Every case needs a window or a pipeline piece that is not built yet, so each is `#[ignore]`d with its owner.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

/// Covers: [S-COM-07][F-UI-13][F-UI-20] o1/c01: opens with every option; Allow enlarge and Center depend on Auto scale
#[test]
#[ignore = "needs the print options window (S-COM-07): B-48"]
fn o1_c01_opens_with_every_option_allow_enlarge_and_center_depend_on_auto_scale() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-COM-07][F-UI-13][F-UI-20] c02: the margin takes a number and the checkboxes keep their state
#[test]
#[ignore = "needs the print options window (S-COM-07): B-48"]
fn c02_the_margin_takes_a_number_and_the_checkboxes_keep_their_state() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-COM-07][F-UI-13][F-UI-20] c03: Preview opens the preview window with the page canvas and Close closes it
#[test]
#[ignore = "needs the print preview window (S-COM-07a): B-48"]
fn c03_preview_opens_the_preview_window_with_the_page_canvas_and_close_closes_it() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-COM-07][F-UI-13][F-UI-20] c04: Cancel closes the options window
#[test]
#[ignore = "needs the print options window (S-COM-07): B-48"]
fn c04_cancel_closes_the_options_window() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-REC-03][F-REC-03] o1/c01: has the four tabs; each opens its own panel
#[test]
#[ignore = "needs the screen recording options window (S-REC-03): B-36"]
fn o1_c01_has_the_four_tabs_each_opens_its_own_panel() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-REC-03][F-REC-03] c02: a custom FFmpeg path is only editable when its checkbox is on
#[test]
#[ignore = "needs the screen recording options window (S-REC-03): B-36"]
fn c02_a_custom_ffmpeg_path_is_only_editable_when_its_checkbox_is_on() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-REC-03][F-REC-03] c03: the encoder choice shows its settings and a slow x264 preset warns
#[test]
#[ignore = "needs the screen recording options window (S-REC-03): B-36"]
fn c03_the_encoder_choice_shows_its_settings_and_a_slow_x264_preset_warns() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-REC-03][F-REC-03] c04: the advanced tab previews the generated command and custom commands make it editable
#[test]
#[ignore = "needs the screen recording options window (S-REC-03): B-36"]
fn c04_the_advanced_tab_previews_the_generated_command_and_custom_commands_make_it_editable() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-REC-03][F-REC-03] c05: Reset options asks first; Cancel keeps the choice and Reset restores the encoding defaults but keeps the FFmpeg path
#[test]
#[ignore = "needs the screen recording options window (S-REC-03): B-36"]
fn c05_reset_options_asks_first_cancel_keeps_the_choice_and_reset_restores_the_encoding_defaults_but_keeps_the_ffmpeg_path()
 {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-COM-02][S-COM-03][F-CU-06][F-UI-20] S-COM-02 o1/c01/c02: asks with the default value selected; OK sends the typed value; Cancel ends the upload
#[test]
#[ignore = "needs the custom uploader running against the mock host with the input box: B-29"]
fn s_com_02_o1_c01_c02_asks_with_the_default_value_selected_ok_sends_the_typed_value_cancel_ends_the_upload()
{
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-COM-02][S-COM-03][F-CU-06][F-UI-20] S-COM-03 c01/c02: shows the text read-only; Copy all puts it on the clipboard
#[test]
#[ignore = "needs the custom uploader running against the mock host with the output box: B-29"]
fn s_com_03_c01_c02_shows_the_text_read_only_copy_all_puts_it_on_the_clipboard() {
    panic!("not ported yet: see the ignore reason");
}
