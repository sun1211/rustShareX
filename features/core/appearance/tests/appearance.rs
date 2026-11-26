//! The appearance rules and commands.
//! Ported from: `$TS packages/ui-dom/test/theme.test.tsx`, `packages/tokens/test/tokens.test.ts` (accent),
//! `apps/desktop/e2e/settings-appearance.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use sx_contracts::origin::Origin;
use sx_feature_appearance::rules::{
    DEFAULT_ACCENT, Theme, ThemeChoice, contrast_ratio, derive_accent, direction, parse_hex,
    relative_luminance, resolve_theme,
};
use sx_feature_appearance::{Appearance, AppearanceState};
use sx_kernel::KernelBuilder;
use sx_kernel::testing::TestKernel;

/// A kernel with English, German, Arabic and Chinese.
fn kernel() -> TestKernel {
    TestKernel::with(KernelBuilder::new().add(Appearance::new(&["en", "de", "ar", "zh-CN"])))
        .start()
        .unwrap()
}

/// Dispatches as the UI.
fn ui(k: &mut TestKernel, id: &str, params: Value) -> Value {
    k.dispatch_as(Origin::Ui, id, params).unwrap().output
}

/// Covers: [F-THEME-01][F-UI-20]
#[test]
fn system_follows_the_os_preference_and_explicit_choices_win() {
    let got = [
        resolve_theme(ThemeChoice::System, true),
        resolve_theme(ThemeChoice::System, false),
        resolve_theme(ThemeChoice::Dark, false),
        resolve_theme(ThemeChoice::Light, true),
    ];
    assert_eq!(got, [Theme::Dark, Theme::Light, Theme::Dark, Theme::Light]);
}

/// Covers: [F-UI-20]
#[test]
fn accent_end_is_each_channel_times_point_nine_rounded() {
    // #09AAFF → 9*0.9=8.1→8, 170*0.9=153, 255*0.9=229.5→230
    assert_eq!(derive_accent("#09AAFF").end, "#0899E6");
}

/// Covers: [F-UI-20]
#[test]
fn foreground_follows_the_contrast_rule() {
    assert_eq!(derive_accent(DEFAULT_ACCENT).foreground, "#12181F");
    assert_eq!(derive_accent("#1F3A8A").foreground, "#FFFFFF");
    // Yellow gets the dark ink.
    assert_eq!(derive_accent("#FFFF00").foreground, "#12181F");
}

/// Covers: [F-UI-20]
#[test]
fn an_invalid_colour_falls_back_to_the_default_accent() {
    // Each malformed colour derives the default accent.
    for bad in ["blue", "", "#0AF", "#GGGGGG", "#09AAFF00", "é12345"] {
        assert_eq!(derive_accent(bad), derive_accent("#09AAFF"), "{bad}");
    }
    // The hash is optional and case does not matter.
    assert_eq!(derive_accent("09aaff"), derive_accent("#09AAFF"));
}

/// Covers: [F-UI-20]
#[test]
fn luminance_and_contrast_follow_the_wcag_threshold() {
    // Black and white are the luminance extremes.
    assert_eq!(relative_luminance([0, 0, 0]), 0.0);
    assert_eq!(relative_luminance([255, 255, 255]), 1.0);
    assert_eq!(contrast_ratio([0, 0, 0], [255, 255, 255]), 21.0);
    assert_eq!(parse_hex("#0AF"), None);
    assert_eq!(parse_hex(" #0AFFEE "), Some([0x0A, 0xFF, 0xEE]));
}

/// Covers: [F-UI-20]
#[test]
fn dark_text_needs_to_beat_light_text_by_the_ratio_not_just_win() {
    // Grey 0x90: dark text is 1.46x better than white, above 1.0 but below 1.75, so white stays.
    assert_eq!(derive_accent("#909090").foreground, "#FFFFFF");
    // A pale accent: dark text wins clearly.
    assert_eq!(derive_accent("#FFFF99").foreground, "#12181F");
}

/// Covers: [F-L10N-01]
#[test]
fn right_to_left_languages_mirror() {
    // A region suffix does not change the base language.
    assert_eq!(direction("ar"), "rtl");
    assert_eq!(direction("ar-EG"), "rtl");
    assert_eq!(direction("he"), "rtl");
    assert_eq!(direction("fa"), "rtl");
    assert_eq!(direction("de"), "ltr");
}

/// Covers: [F-L10N-01]
#[test]
fn choosing_a_language_switches_live_and_automatic_follows_the_os() {
    let mut k = kernel();
    // 1. German
    let out = ui(&mut k, "appearance.configure", json!({ "language": "de" }));
    assert_eq!(
        (out["language"].as_str(), out["direction"].as_str()),
        (Some("de"), Some("ltr"))
    );
    // 2. A right-to-left language mirrors the layout
    let out = ui(&mut k, "appearance.configure", json!({ "language": "ar" }));
    assert_eq!(
        (out["language"].as_str(), out["direction"].as_str()),
        (Some("ar"), Some("rtl"))
    );
    // 3. Automatic follows the OS language; a regional tag matches by its language part
    ui(&mut k, "appearance.configure", json!({ "language": "Automatic" }));
    let out = ui(
        &mut k,
        "appearance.os_changed",
        json!({ "prefersDark": false, "language": "de-AT" }),
    );
    assert_eq!(out["language"], "de");
    // An OS language without a translation shows English.
    let out = ui(
        &mut k,
        "appearance.os_changed",
        json!({ "prefersDark": false, "language": "sv" }),
    );
    assert_eq!(out["language"], "en");
    // Case of the choice does not matter and the canonical tag is kept.
    let out = ui(&mut k, "appearance.configure", json!({ "language": "ZH-cn" }));
    assert_eq!(out["language"], "zh-CN");
}

/// Covers: [F-L10N-01]
#[test]
fn an_unknown_language_is_refused_and_changes_nothing() {
    // A started kernel with its default state.
    let mut k = kernel();
    ui(
        &mut k,
        "appearance.configure",
        json!({ "language": "de", "theme": "dark" }),
    );
    let before = k.view().get::<AppearanceState>().unwrap().clone();
    let err = k.dispatch_as(
        Origin::Ui,
        "appearance.configure",
        json!({ "language": "xx", "theme": "light" }),
    );
    assert!(err.is_err());
    assert_eq!(*k.view().get::<AppearanceState>().unwrap(), before);
}

/// Covers: [F-THEME-01]
#[test]
fn theme_choice_and_accent_restyle_every_window_through_the_state() {
    let mut k = kernel();
    // Light and dark restyle at once; the revision tells windows to redraw.
    let rev = k.view().get::<AppearanceState>().unwrap().revision;
    let out = ui(&mut k, "appearance.configure", json!({ "theme": "light" }));
    assert_eq!(out["theme"], "light");
    let out = ui(
        &mut k,
        "appearance.configure",
        json!({ "theme": "dark", "accent": "#e5484d" }),
    );
    assert_eq!(out["theme"], "dark");
    assert_eq!(out["accent"]["start"], "#E5484D");
    assert_eq!(k.view().get::<AppearanceState>().unwrap().revision, rev + 2);
    // System follows the OS preference live.
    ui(&mut k, "appearance.configure", json!({ "theme": "system" }));
    assert_eq!(
        ui(&mut k, "appearance.os_changed", json!({ "prefersDark": true }))["theme"],
        "dark"
    );
    assert_eq!(
        ui(&mut k, "appearance.os_changed", json!({ "prefersDark": false }))["theme"],
        "light"
    );
    // An explicit choice ignores the OS.
    ui(&mut k, "appearance.configure", json!({ "theme": "dark" }));
    assert_eq!(
        ui(&mut k, "appearance.os_changed", json!({ "prefersDark": false }))["theme"],
        "dark"
    );
}
