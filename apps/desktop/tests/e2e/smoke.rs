//! Port of `$TS` `apps/desktop/e2e/smoke.test.ts` (flows 01, 05): the seed suite of the harness.
//!
//! The launch test runs with what the app has today: an empty personal folder, the main window and the registered
//! engine commands (the tray menu and the default hotkeys come with B-18). The capture, overlay and hotkey tests need
//! the display fake (R5-13), the overlay and the hotkey wiring; they have no test yet and are listed in
//! `E2E-REPORT.md` with their `$TS` names.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::sync::OnceLock;
use sx_e2e_client::harness::{command_ids, when_idle};
use sx_e2e_client::session::{FileSession, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

/// The app launch of this file.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// Covers: [F-APP-01][FS-01-01] launch: starts with an empty personal folder and shows the main window (tray menu and default hotkeys: B-18)
#[test]
fn starts_with_an_empty_personal_folder_and_shows_the_main_window() {
    run_test(&APP, &options(), "smoke", "launch", |s| {
        when_idle(&mut s.client)?;
        // 1. The personal folder holds no captures and no settings written by the app besides its log
        assert!(sx_e2e_client::harness::screenshot_files(&s.personal_folder).is_empty());
        assert!(sx_e2e_client::harness::read_application_config(&s.personal_folder)?.is_none());
        // 2. The main window is drawn and the engine knows the catalog
        let tree = s.client.inspect("main")?;
        let ids = sx_e2e_client::screens::test_ids_in(&tree);
        assert!(ids.iter().any(|id| id == "s-main-root"), "{ids:?}");
        let commands = command_ids(&mut s.client)?;
        assert!(
            commands.iter().any(|id| id == "actions.defaults"),
            "no actions.defaults in {} commands",
            commands.len()
        );
        Ok(())
    })
    .unwrap();
}
