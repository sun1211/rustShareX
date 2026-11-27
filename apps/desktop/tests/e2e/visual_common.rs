//! Port of `$TS` `apps/desktop/e2e/visual-common.test.ts` (D20): light and dark visual baselines of the common windows
//! S-COM-01..09 and S-NEW-01, S-NEW-02, S-NEW-06. No baselines exist for these windows (R5-15 gap), and several windows are
//! not built, so every case is `#[ignore]`d until the visual comparison sheet (B-52) records them.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

/// Covers: [D20] [S-COM-01] message box
#[test]
#[ignore = "needs a prompt hook (`ui.askPrompt`) and the baseline images: B-52"]
fn s_com_01_message_box() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [D20] [S-COM-02] input box
#[test]
#[ignore = "needs a prompt hook (`ui.askPrompt`) and the baseline images: B-52"]
fn s_com_02_input_box() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [D20] [S-COM-03] output box
#[test]
#[ignore = "needs a prompt hook (`ui.askPrompt`) and the baseline images: B-52"]
fn s_com_03_output_box() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [D20] [S-COM-04] error window
#[test]
#[ignore = "needs a prompt hook (`ui.askPrompt`) and the baseline images: B-52"]
fn s_com_04_error_window() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [D20] [S-COM-05] select box
#[test]
#[ignore = "needs a prompt hook (`ui.askPrompt`) and the baseline images: B-52"]
fn s_com_05_select_box() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [D20] [S-NEW-06] FFmpeg missing prompt
#[test]
#[ignore = "needs the FFmpeg missing prompt hook and the baseline images: B-52"]
fn s_new_06_ffmpeg_missing_prompt() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [D20] [S-COM-06] color picker
#[test]
#[ignore = "needs the colour picker window (B-44) and the baseline images (B-52)"]
fn s_com_06_color_picker() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [D20] [S-COM-07] print options
#[test]
#[ignore = "needs the print options window (B-48), the editor (B-22) and the baseline images (B-52)"]
fn s_com_07_print_options() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [D20] [S-COM-08] update available
#[test]
#[ignore = "needs the update window (B-51) and the baseline images (B-52)"]
fn s_com_08_update_available() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [D20] [S-NEW-01][S-NEW-02] onboarding and checklist page
#[test]
#[ignore = "needs the start-up onboarding (R5-15 gap) and the baseline images: B-52"]
fn s_new_01_s_new_02_onboarding_and_checklist_page() {
    panic!("not ported yet: see the ignore reason");
}
