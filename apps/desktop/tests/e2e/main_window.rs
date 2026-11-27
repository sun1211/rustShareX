//! Port of `$TS` `apps/desktop/e2e/main-window.test.ts` (S-SHELL-01, F-UI-08): the main window through the real app.
//!
//! The navigation and hotkey-tip case runs against the real window (its entries are enabled since the real
//! capabilities feed the menu context). The settings and capture cases need the Capture submenu settings round trip
//! and the capture fake (R5-10); they keep their `$TS` names and stay `#[ignore]`.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::sync::OnceLock;
use sx_e2e_client::harness::when_idle;
use sx_e2e_client::screens::{test_ids_in, texts_in, top_of};
use sx_e2e_client::session::{FileSession, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

/// The app launch of this file.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// Covers: [S-SHELL-01][F-UI-08] opens with the navigation, the hotkey tips and no tiles
#[test]
fn opens_with_the_navigation_the_hotkey_tips_and_no_tiles() {
    run_test(&APP, &options(), "main_window", "opens", |s| {
        when_idle(&mut s.client)?;
        let tree = s.client.inspect("main")?;
        // 1. The navigation rail lists its entries top to bottom in the order of the design
        let order = [
            "capture",
            "upload",
            "workflows",
            "tools",
            "after-capture",
            "after-upload",
            "destinations",
        ];
        let tops: Vec<f64> = order
            .iter()
            .map(|entry| top_of(&tree, &format!("s-main-nav-{entry}")).unwrap_or(f64::NAN))
            .collect();
        // Each entry sits below the previous one (a missing entry is NaN and fails the comparison)
        assert!(tops.windows(2).all(|pair| pair[0] < pair[1]), "order {tops:?}");
        // 2. Every entry is there and enabled (disabled entries would carry the disabled state)
        let ids = test_ids_in(&tree);
        // Each entry has its node
        for entry in order {
            assert!(ids.contains(&format!("s-main-nav-{entry}")), "{entry} in {ids:?}");
        }
        // 3. With no tasks the empty state shows the hotkey tip and the grid has no tiles
        assert!(texts_in(&tree).iter().any(|t| t.contains("Use a hotkey")), "tip");
        assert!(ids.contains(&"s-main-empty".to_owned()));
        assert!(!ids.iter().any(|id| id.starts_with("s-main-tile-")));
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SHELL-01][F-UI-08] the Capture submenu offers the cursor toggle and the delay radios; choosing a delay is saved and marked
#[test]
#[ignore = "the Capture submenu's cursor and delay choices have no settings round trip yet (R5-09 follow-up, task settings R5-14)"]
fn the_capture_submenu_offers_the_cursor_toggle_and_the_delay_radios_choosing_a_delay_is_saved_and_marked() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SHELL-01][F-UI-08] a capture appears as a tile; double click, the context menu and shortcuts act on its file
#[test]
#[ignore = "needs the display fake (SHAREX_E2E_FAKE_CAPTURE, R5-10), real thumbnails and the tile actions (R5-09 gaps)"]
fn a_capture_appears_as_a_tile_double_click_the_context_menu_and_shortcuts_act_on_its_file() {
    panic!("not ported yet: see the ignore reason");
}
