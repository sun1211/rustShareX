//! The language and theme options of `$TS` `settings-appearance.test.ts` (B-21, card R5-21).
#![cfg(feature = "e2e")]
#![allow(clippy::panic)]

/// Covers: [F-L10N-01] choosing a language switches every open window at once (no restart), right-to-left languages mirror; Automatic follows the OS
#[test]
#[ignore = "the language switch of open windows and the right-to-left mirroring need the translations and themes E2E: B-51"]
fn choosing_a_language_switches_every_open_window_at_once_right_to_left_languages_mirror_automatic_follows_the_os()
 {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-THEME-01] system / light / dark and the accent colour restyle every window
#[test]
#[ignore = "restyling every window needs the themes E2E and screenshots: B-51"]
fn system_light_dark_and_the_accent_colour_restyle_every_window() {
    panic!("not ported yet: see the ignore reason");
}
