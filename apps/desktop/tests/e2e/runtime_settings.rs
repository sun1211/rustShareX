//! The runtime settings of `$TS` `runtime-settings.test.ts` (B-21, card R5-21): a settings edit is applied by the
//! running app at once, without a restart.
#![cfg(feature = "e2e")]
#![allow(clippy::panic)]

/// Covers: [FS-01-10][S-SET-01] Show tray icon off hides the tray icon at once; on brings it back
#[test]
#[ignore = "the control channel cannot tell whether the tray icon is shown: B-10 (tray and menus E2E)"]
fn show_tray_icon_off_hides_the_tray_icon_at_once_on_brings_it_back() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [FS-01-10] a new tray left-click action runs on the next click
#[test]
#[ignore = "the control channel has no tray icon click: B-10 (tray and menus E2E)"]
fn a_new_tray_left_click_action_runs_on_the_next_click() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [FS-01-10][F-APP-14] Disable hotkeys unregisters the workflow hotkeys and re-enabling registers them again
#[test]
#[ignore = "the app does not re-register hotkeys after a DisableHotkeys edit (the saved flag changes, the registered set does not): B-9 (R5-09: the DisableHotkeys job is still pending in `jobs.mark_pending`)"]
fn disable_hotkeys_unregisters_the_workflow_hotkeys_and_re_enabling_registers_them_again() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [FS-01-10][F-APP-14] a manual proxy entered in the settings is used by the next upload; None goes direct again
#[test]
#[ignore = "needs a recorded upload request to see the proxy used: B-33 (E2E uploads)"]
fn a_manual_proxy_entered_in_the_settings_is_used_by_the_next_upload_none_goes_direct_again() {
    panic!("not ported yet: see the ignore reason");
}
