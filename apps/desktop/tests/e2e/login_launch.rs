//! Port of `$TS` `apps/desktop/e2e/login-launch.test.ts` (F-INT-08, F-INT-01, PS-09): a start by the OS login item behaves like
//! `-silent`. `SHAREX_E2E_LOGIN_LAUNCH` is read into the e2e fakes but no start-up code consumes it yet, so the login launch
//! still shows the main window.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

/// Covers: [F-INT-08][F-INT-01][PS-09] a login launch comes up in the tray with the hotkeys and no main window, like -silent
#[test]
#[ignore = "the start-up does not consume `SHAREX_E2E_LOGIN_LAUNCH` (login item start): B-51"]
fn a_login_launch_comes_up_in_the_tray_with_the_hotkeys_and_no_main_window_like_silent() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-INT-08][F-INT-01][PS-09] a normal start (no login item) still shows the main window
#[test]
#[ignore = "needs a control hook that reports whether the main window is shown: B-51 (with the login launch)"]
fn a_normal_start_no_login_item_still_shows_the_main_window() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-INT-08][F-INT-01][PS-09] a login launch with the tray icon off still shows the main window: the app is never invisible
#[test]
#[ignore = "the start-up does not consume `SHAREX_E2E_LOGIN_LAUNCH` (login item start): B-51"]
fn a_login_launch_with_the_tray_icon_off_still_shows_the_main_window_the_app_is_never_invisible() {
    panic!("not ported yet: see the ignore reason");
}
