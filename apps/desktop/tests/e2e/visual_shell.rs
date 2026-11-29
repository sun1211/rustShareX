//! Port of `$TS` `apps/desktop/e2e/visual-shell.test.ts` (D20, S-SHELL-01..13): baselines of the shell windows.
//!
//! The main window cases (S-SHELL-01, 02, 03) compare a screenshot of the real window with its baseline under
//! `apps/desktop/tests/e2e/visual/<os>/` (`UPDATE_BASELINES=1` writes a missing one). The shell draws a fixed dark
//! theme today, so only the dark picture exists; the light one waits for the theme to follow the setting (R5-09
//! follow-up). The thumbnails case needs captured tasks (capture fake R5-10) and the other windows are not built yet;
//! they have no test yet and are listed in `E2E-REPORT.md` with their `$TS` names.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::path::PathBuf;
use std::sync::OnceLock;
use sx_e2e_client::harness::when_idle;
use sx_e2e_client::screens::Theme;
use sx_e2e_client::session::{FileSession, SessionOptions, run_test};
use sx_e2e_client::visual::{Update, compare_baseline};

static APP: FileSession = OnceLock::new();

/// The app launch of this file.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// Compares the main window with the baseline `name` (dark theme), failing with the difference.
fn expect_baseline(client: &mut sx_e2e_client::client::Client, name: &str) -> Result<(), String> {
    // The picture of the window as the user sees it
    let png = client.screenshot("main")?;
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/e2e/visual");
    let update = Update::from_env(std::env::var("UPDATE_BASELINES").ok().as_deref());
    // A difference or a missing baseline is the test's failure
    match compare_baseline(&root, std::env::consts::OS, name, Theme::Dark, &png, update)? {
        Some(message) => Err(message),
        None => Ok(()),
    }
}

/// Covers: [D20][S-SHELL-01] main window with its hotkey empty state (dark only)
#[test]
fn s_shell_01_main_window_with_its_hotkey_empty_state() {
    run_test(&APP, &options(), "visual_shell", "empty state", |s| {
        when_idle(&mut s.client)?;
        expect_baseline(&mut s.client, "s-shell-01")
    })
    .unwrap();
}

/// Covers: [D20][S-SHELL-02] navigation rail (dark only)
#[test]
fn s_shell_02_navigation_rail() {
    run_test(&APP, &options(), "visual_shell", "rail", |s| {
        when_idle(&mut s.client)?;
        expect_baseline(&mut s.client, "s-shell-02")
    })
    .unwrap();
}

/// Covers: [D20][S-SHELL-03] tools flyout (dark only)
#[test]
fn s_shell_03_tools_flyout() {
    run_test(&APP, &options(), "visual_shell", "flyout", |s| {
        when_idle(&mut s.client)?;
        // The Tools button opens the grid of tools
        s.client.click_id("s-main-nav-tools")?;
        expect_baseline(&mut s.client, "s-shell-03")
    })
    .unwrap();
}
