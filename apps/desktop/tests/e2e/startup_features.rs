//! Port of `$TS` `apps/desktop/e2e/startup-features.test.ts` (F-APP-12, F-APP-22): the mouse highlighter that activates with
//! ShareX, and the toast that follows a settings file that cannot be written.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

/// Covers: [F-APP-12] AutoActivate starts the highlighting with ShareX (one overlay per display); without it nothing starts
#[test]
#[ignore = "needs the mouse highlighter overlay: B-44"]
fn autoactivate_starts_the_highlighting_with_sharex_one_overlay_per_display_without_it_nothing_starts() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-APP-22] an unwritable settings folder shows the 'Failed to save settings' toast with the antivirus / folder access hint
#[test]
#[ignore = "needs the toast tree of a settings save failure (hint `antivirus-or-folder-access`): B-30"]
fn an_unwritable_settings_folder_shows_the_failed_to_save_settings_toast_with_the_antivirus_folder_access_hint()
 {
    panic!("not ported yet: see the ignore reason");
}
