//! Port of `$TS` `apps/desktop/e2e/smoke.test.ts` (flows 01, 05): the seed suite of the harness.
//!
//! The launch test runs with what the app has today: an empty personal folder, the main window and the registered
//! engine commands (the tray menu and the default hotkeys come with B-18). The capture, overlay and hotkey tests need
//! the display fake (R5-13), the overlay and the hotkey wiring; they keep their `$TS` names and stay `#[ignore]`.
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

/// Covers: [F-CAP-01][FS-05-01] PrintScreen on one display saves the exact pixels of the fixture
#[test]
#[ignore = "needs the display fake (SHAREX_E2E_FAKE_CAPTURE, R5-13) and the capture pipeline"]
fn printscreen_on_one_display_saves_the_exact_pixels_of_the_fixture() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-CAP-01][FS-05-01] two displays with different scale factors are stitched into one virtual screen
#[test]
#[ignore = "needs the display fake (SHAREX_E2E_FAKE_CAPTURE, R5-13) and the capture pipeline"]
fn two_displays_with_different_scale_factors_are_stitched_into_one_virtual_screen() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-RGN-02][FS-05-03] a drag on the overlay saves exactly the selected rectangle and the rectangle is remembered
#[test]
#[ignore = "needs the region overlay (B-24) and the display fake"]
fn a_drag_on_the_overlay_saves_exactly_the_selected_rectangle_and_the_rectangle_is_remembered() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-RGN-02][FS-05-03] Escape cancels the capture: no task, no file
#[test]
#[ignore = "needs the region overlay (B-24) and the display fake"]
fn escape_cancels_the_capture_no_task_no_file() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-HK-03] pressing a registered accelerator runs its workflow
#[test]
#[ignore = "needs the default hotkeys wired to workflows (B-18) and the press_accelerator helper"]
fn pressing_a_registered_accelerator_runs_its_workflow() {
    panic!("not ported yet: see the ignore reason");
}
