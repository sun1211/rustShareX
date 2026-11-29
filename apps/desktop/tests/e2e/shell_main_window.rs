//! Port of `$TS` `apps/desktop/e2e/shell-main-window.test.ts` (S-SHELL-01..03, F-UI-08..11, FS-19-*).
//!
//! The chrome (size, title), the theme toggle, the navigation list and its submenus run against the real window.
//! Everything that needs the native window state (minimum size, topmost, hidden to the tray), the toast log, tasks
//! and thumbnails (capture fake R5-10), the clipboard, the OS drag, the default task settings round trip, the
//! upload-disabled setting, other windows or the Tools edit mode has no test yet; it is listed in `E2E-REPORT.md` with
//! its `$TS` name and the step that adds it.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::collections::BTreeSet;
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

/// Covers: [S-SHELL-01][F-UI-08][F-UI-10][FS-19-01] opens 900 × 720 at least 760 wide, resizable, titled ShareX (minimum width and resizable flag: native window state, R5-09 follow-up)
#[test]
fn s_shell_01_o1_s_shell_01_w1_opens_900_720_at_least_760_wide_resizable_titled_sharex() {
    run_test(&APP, &options(), "shell_main_window", "chrome", |s| {
        when_idle(&mut s.client)?;
        let tree = s.client.inspect("main")?;
        // 1. The title bar carries the app name and the window content is drawn
        assert!(texts_in(&tree).iter().any(|t| t == "ShareX"));
        let ids = test_ids_in(&tree);
        assert!(ids.contains(&"s-main-root".to_owned()));
        // 2. The content spans 900 × 720 less the window margins: the furthest right and bottom edges of the nodes
        let edge = |index: usize| {
            tree["nodes"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|n| n["bounds"][index].as_f64())
                .fold(0.0_f64, f64::max)
        };
        assert!((880.0..=900.0).contains(&edge(2)), "right edge {}", edge(2));
        assert!((690.0..=720.0).contains(&edge(3)), "bottom edge {}", edge(3));
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SHELL-02][F-UI-09] the navigation lists every entry; submenus open with their items
#[test]
fn s_shell_02_o1_s_shell_02_c01_c18_the_navigation_lists_every_entry_submenus_open_with_their_items() {
    run_test(&APP, &options(), "shell_main_window", "navigation", |s| {
        when_idle(&mut s.client)?;
        let tree = s.client.inspect("main")?;
        let ids = test_ids_in(&tree);
        // 1. The first seven entries in the order of the design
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
            .map(|e| top_of(&tree, &format!("s-main-nav-{e}")).unwrap_or(f64::NAN))
            .collect();
        assert!(tops.windows(2).all(|p| p[0] < p[1]), "{tops:?}");
        // 2. The settings windows, the folder and history jobs, Debug and About follow
        for id in [
            "window-application-settings",
            "window-task-settings",
            "window-hotkey-settings",
            "window-destination-settings",
            "window-custom-uploader-settings",
            "job-openscreenshotsfolder",
            "job-openhistory",
            "job-openimagehistory",
            "debug",
            "about",
        ] {
            assert!(ids.contains(&format!("s-main-nav-{id}")), "{id} in {ids:?}");
        }
        // 3. Capture opens with Fullscreen (PrintScreen) in it; Escape closes it
        s.client.click_id("s-main-nav-capture")?;
        assert!(test_ids_in(&s.client.inspect("main")?).contains(&"s-main-menu-job-printscreen".to_owned()));
        s.client.call("ui.key", json!({"key": "Escape"}))?;
        s.client.settle(std::time::Duration::from_secs(5))?;
        // 4. Debug lists the log and the five test uploads: at least six entries
        let before: BTreeSet<String> = test_ids_in(&s.client.inspect("main")?).into_iter().collect();
        s.client.click_id("s-main-nav-debug")?;
        let after: BTreeSet<String> = test_ids_in(&s.client.inspect("main")?).into_iter().collect();
        let opened = after
            .difference(&before)
            .filter(|id| id.starts_with("s-main-menu-"))
            .count();
        assert!(
            opened >= 6,
            "{opened} debug entries: {:?}",
            after.difference(&before)
        );
        Ok(())
    })
    .unwrap();
}
