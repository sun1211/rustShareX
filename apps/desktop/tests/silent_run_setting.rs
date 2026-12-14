//! The `SilentRun` setting is read from `ApplicationConfig.json` before the main window exists (FR-54, v4/03 A-8).
//!
//! Spec (`$TS` = commit `6f1119d1`): `apps/desktop/src/main/index.ts:1626` passes `services.settings.getApplication().silentRun`
//! to `shouldShowMainWindowAtStart`, and `app-service.ts` `shouldShowMainWindow` = `!((silentFlag || silentRunSetting) &&
//! showTray)`: the setting keeps the window closed like `-silent`. A missing member is the schema default, off
//! (`libs/config/src/generated.rs`: `SilentRun` default false). Covers: [F-APP-01] [F-INT-01]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sharex_desktop::main_bounds::silent_run_of_file;
use std::path::Path;
use sx_platform::fake::MemoryFileSystem;

/// A personal folder whose `ApplicationConfig.json` holds `text` (`None`: no file).
fn personal_with(text: Option<&str>) -> MemoryFileSystem {
    let fs = MemoryFileSystem::new();
    // A file only when the case has one
    if let Some(text) = text {
        fs.seed(Path::new("/p/ApplicationConfig.json"), text.as_bytes());
    }
    fs
}

/// Spec: the setting on starts silent, off or absent does not.
#[test]
fn silent_run_on_starts_silent_and_off_or_absent_does_not() {
    // One row per document: the text of the file and what the start decides
    for (document, expected) in [
        (r#"{"SilentRun": true}"#, true),
        (r#"{"SilentRun": false}"#, false),
        (r#"{"ShowTray": true}"#, false),
    ] {
        let fs = personal_with(Some(document));
        assert_eq!(silent_run_of_file(&fs, Path::new("/p")), expected, "{document}");
    }
}

/// Edge cases (empty, invalid, failure): no file, an empty file, a broken file and a value of the wrong kind all start normally.
#[test]
fn a_missing_empty_broken_or_wrongly_typed_value_starts_normally() {
    // One row per input that must not hide the window
    for document in [
        None,
        Some(""),
        Some("{ not json"),
        Some(r#"{"SilentRun": "yes"}"#),
        Some(r#"{"SilentRun": 1}"#),
    ] {
        let fs = personal_with(document);
        assert!(!silent_run_of_file(&fs, Path::new("/p")), "{document:?}");
    }
}

/// Spec (`$TS` `startup.test.ts` "the main window at start-up", `app-service.test.ts`): `-silent` and the SilentRun setting keep
/// the window closed only while the tray icon is shown; without one the app is never invisible.
#[test]
fn a_silent_start_keeps_the_window_closed_only_while_the_tray_icon_is_shown() {
    // One row per (flag, setting, tray shown) with what the start decides
    for (flag, setting, tray, shown) in [
        (false, false, true, true),
        (true, false, true, false),
        (false, true, true, false),
        (true, true, true, false),
        (true, false, false, true),
        (false, true, false, true),
        (false, false, false, true),
    ] {
        assert_eq!(
            sharex_desktop::startup::should_show_main_window(flag, setting, tray),
            shown,
            "flag={flag} setting={setting} tray={tray}"
        );
    }
}

/// Spec: `ShowTray` is read from the file like `SilentRun`; the schema default is on, and a broken value counts as the default.
#[test]
fn show_tray_is_read_from_the_file_with_the_schema_default_on() {
    // One row per document: the text of the file and whether the tray icon is shown
    for (document, expected) in [
        (None, true),
        (Some(""), true),
        (Some("{ not json"), true),
        (Some(r#"{"ShowTray": "no"}"#), true),
        (Some(r#"{"SilentRun": true}"#), true),
        (Some(r#"{"ShowTray": true}"#), true),
        (Some(r#"{"ShowTray": false}"#), false),
    ] {
        let fs = personal_with(document);
        assert_eq!(
            sharex_desktop::main_bounds::show_tray_of_file(&fs, Path::new("/p")),
            expected,
            "{document:?}"
        );
    }
}
