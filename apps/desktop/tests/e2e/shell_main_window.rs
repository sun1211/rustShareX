//! Port of `$TS` `apps/desktop/e2e/shell-main-window.test.ts` (S-SHELL-01..03, F-UI-08..11, FS-19-*).
//!
//! The chrome (size, title), the theme toggle, the navigation list and its submenus run against the real window.
//! Everything that needs the native window state (minimum size, topmost, hidden to the tray), the toast log, tasks
//! and thumbnails (capture fake R5-10), the clipboard, the OS drag, the default task settings round trip, the
//! upload-disabled setting, other windows or the Tools edit mode keeps its `$TS` name and stays `#[ignore]` with the
//! step that adds it.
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

/// Covers: [S-SHELL-01][F-UI-08][F-UI-10][FS-19-01] the theme toggle switches the theme; the pin toggles always-on-top on the native window
#[test]
#[ignore = "the shell draws a fixed dark theme and the toggle's settings.set does not reach the appearance feature; the pin has no native window state either (R5-09 follow-up)"]
fn s_shell_01_c01_the_theme_toggle_switches_the_theme_the_pin_toggles_always_on_top_on_the_native_window() {
    panic!("not ported yet: see the ignore reason");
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

/// Covers: [F-APP-20][FS-19-11][S-SHELL-01] closing hides to the tray, the first time with the toast
#[test]
#[ignore = "needs the native window state and the toast log (R5-09 follow-up, toasts R5-12)"]
fn f_app_20_fs_19_11_s_shell_01_w1_closing_hides_to_the_tray_the_first_time_with_the_toast() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SHELL-01] the empty state lists the configured hotkeys with their status
#[test]
#[ignore = "the main window's default data provider supplies no workflows or hotkey statuses, so the empty state draws no hotkey-tip rows (R5-09 follow-up; checked in R5-15: s-main-hotkey-tip-* absent)"]
fn s_shell_01_c13_s_shell_01_s01_the_empty_state_lists_the_configured_hotkeys_with_their_status() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SHELL-01] dragging files over the window shows the drop overlay
#[test]
#[ignore = "the control channel cannot start an OS drag-enter over the window (R5-07 follow-up)"]
fn s_shell_01_c14_s_shell_01_s04_dragging_files_over_the_window_shows_the_drop_overlay() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SHELL-02] an after-capture checkbox is saved to the default task settings
#[test]
#[ignore = "the after-capture menu actions have no intent that writes the default task settings yet (R5-09 follow-up)"]
fn s_shell_02_c07_an_after_capture_checkbox_is_saved_to_the_default_task_settings() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [FS-19-02][S-SHELL-02][S-SHELL-01] with uploads disabled the Upload entry is disabled, not removed
#[test]
#[ignore = "the DisableUpload setting is not part of the main window's menu data yet (R5-09 follow-up)"]
fn fs_19_02_s_shell_02_c02_s_shell_01_c04_with_uploads_disabled_the_upload_entry_is_disabled_not_removed() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [FS-19-09] Upload disabled gates Upload, After upload tasks, Destinations, Destination settings and Custom uploader settings; the rest stays enabled
#[test]
#[ignore = "the DisableUpload setting is not part of the main window's menu data yet (R5-09 follow-up)"]
fn fs_19_09_upload_disabled_gates_upload_after_upload_tasks_destinations_destination_settings_and_custom_uploader_settings_the_rest_stays_enabled()
 {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SHELL-02] History opens S-HIST-01; About opens S-SHELL-06
#[test]
#[ignore = "the History window (R7-14) is not registered yet; the About window opens from the navigation (shell_app_windows, R5-15)"]
fn s_shell_02_c16_s_shell_02_c18_history_opens_s_hist_01_about_opens_s_shell_06() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [FS-19-02][FS-19-10][S-SHELL-03] Tools opens the grid by category; edit mode hides a tool and Finish editing keeps it hidden
#[test]
#[ignore = "the Tools flyout edit mode (hide a tool, Finish editing) is a gap of R5-09 (R5-09 follow-up)"]
fn fs_19_02_fs_19_10_s_shell_03_o1_s_shell_03_c01_tools_opens_the_grid_by_category_edit_mode_hides_a_tool_and_finish_editing_keeps_it_hidden()
 {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SHELL-01][F-TASK-28][FS-19-03][FS-19-07] tiles have title, picture and selection; Ctrl and Shift click select
#[test]
#[ignore = "needs captured tasks (capture fake R5-10) and real thumbnails (R5-09 follow-up)"]
fn s_shell_01_c05_c11_s_shell_01_k01_tiles_have_title_picture_and_selection_ctrl_and_shift_click_select() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SHELL-01][F-TASK-28][FS-19-03][FS-19-07] the context menu of an image file lists the applicable entries in order; the background menu clears
#[test]
#[ignore = "needs captured tasks (capture fake R5-10) and real thumbnails (R5-09 follow-up)"]
fn s_shell_01_m01_m28_the_context_menu_of_an_image_file_lists_the_applicable_entries_in_order_the_background_menu_clears()
 {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SHELL-01][F-TASK-28][FS-19-03][FS-19-07] Enter, copy and command shortcuts act on the selection
#[test]
#[ignore = "needs captured tasks (capture fake R5-10), the clipboard fake and the OS opener fake (R5-09 follow-up)"]
fn s_shell_01_k02_k15_enter_copy_and_command_shortcuts_act_on_the_selection() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SHELL-01][F-TASK-29][FS-19-04] dragging a tile starts an OS file drag of its file
#[test]
#[ignore = "needs captured tasks (capture fake R5-10) and an OS drag observation (R5-09 follow-up)"]
fn s_shell_01_m29_dragging_a_tile_starts_an_os_file_drag_of_its_file() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [S-SHELL-01][F-TASK-29][FS-19-04] dropping one image tile on another's Vertical zone combines both into a new task
#[test]
#[ignore = "needs captured tasks (capture fake R5-10) and the combine pipeline (R5-09 follow-up)"]
fn s_shell_01_c12_s_shell_01_s05_s_shell_01_m25_dropping_one_image_tile_on_another_s_vertical_zone_combines_both_into_a_new_task()
 {
    panic!("not ported yet: see the ignore reason");
}
