//! Port of `$TS` `apps/desktop/e2e/cov-d-main-window.test.ts` (S-SHELL-01, F-UI-01): title bar, empty state and tiles.
//!
//! The title bar and the empty state run against the real window. The default hotkeys are not registered yet (B-18),
//! so the tips are the single hint line the window shows today. The two tile cases need tasks (capture fake R5-10), an
//! upload to follow and a video thumbnail; they keep their `$TS` names and stay `#[ignore]`.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::sync::OnceLock;
use sx_e2e_client::harness::when_idle;
use sx_e2e_client::screens::{test_ids_in, texts_in};
use sx_e2e_client::session::{FileSession, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

/// The app launch of this file.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// Covers: [S-SHELL-01][F-UI-01] shows the title bar with the app name and, with no tasks, the configured hotkeys as tips (per-hotkey rows: B-18)
#[test]
fn shows_the_title_bar_with_the_app_name_and_with_no_tasks_the_configured_hotkeys_as_tips() {
    run_test(&APP, &options(), "cov_d_main_window", "title bar", |s| {
        when_idle(&mut s.client)?;
        let tree = s.client.inspect("main")?;
        let ids = test_ids_in(&tree);
        // 1. The title bar carries the app name exactly once
        assert_eq!(ids.iter().filter(|id| *id == "s-main-title").count(), 1);
        assert!(texts_in(&tree).iter().any(|t| t == "ShareX"));
        // 2. The empty state is drawn with its hint, and there is no thumbnail grid
        assert!(ids.contains(&"s-main-empty".to_owned()), "{ids:?}");
        assert!(texts_in(&tree).iter().any(|t| t.contains("Use a hotkey")));
        assert!(!ids.contains(&"s-main-grid".to_owned()));
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SHELL-01][F-UI-01] a running upload's tile has a progress bar that goes away when the task completes
#[test]
#[ignore = "needs a task fed through the channel and the mock uploader (capture fake R5-10, upload R7-13)"]
fn a_running_upload_s_tile_has_a_progress_bar_that_goes_away_when_the_task_completes() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SHELL-01][F-UI-01] a video file's tile has the play badge, and its right click opens the task menu
#[test]
#[ignore = "needs a video task (capture fake R5-10), a video thumbnail and the tile context menu (R5-09 follow-up)"]
fn a_video_file_s_tile_has_the_play_badge_and_its_right_click_opens_the_task_menu() {
    panic!("not ported yet: see the ignore reason");
}
