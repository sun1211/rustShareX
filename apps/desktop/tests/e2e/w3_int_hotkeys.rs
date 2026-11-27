//! Hotkey registration failures and fullscreen suppression (plan B-20, card R5-17; `$TS` `w3-int-hotkeys.test.ts`).
#![cfg(feature = "e2e")]

/// Covers: [FS-03-10] a PrtSc that cannot be registered on Windows gets the failed status and a message naming the Snipping Tool
#[test]
#[ignore = "SHAREX_E2E_HOTKEY_PLATFORM is parsed but never applied, and the failure message names no tool: owner step"]
fn a_failed_prtsc_on_windows_names_the_snipping_tool() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-HK-06] DisableHotkeysOnFullscreen ignores hotkeys while a fullscreen app is in front; off, the same press captures
#[test]
#[ignore = "the fake window list with a fullscreen flag and the display fake: owner step"]
fn disable_on_fullscreen_ignores_hotkeys_in_front_of_a_fullscreen_app() {
    panic!("not ported yet: see the ignore reason");
}
