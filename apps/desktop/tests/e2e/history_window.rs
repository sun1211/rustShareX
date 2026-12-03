//! E2E: the history window (S-HIST-01): the toolbar, the advanced filter panel, the empty state and the stats, import and
//! settings popups open and close. Ported from `$TS apps/desktop/e2e/history-window.test.ts` (8 cases).
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{trigger_job, wait_for};
use sx_e2e_client::main_window::node_in;
use sx_e2e_client::session::{FileSession, SessionOptions, run_test};
use sx_platform::history_db::HistoryItem;

#[path = "history_support.rs"]
mod history_support;
use history_support::{
    Content, count, enabled, expect_rows, favorite, fill, item, open, press, reseed, value_of, wait_gone,
    wait_node, write_file,
};

static APP: FileSession = OnceLock::new();

/// The app with a personal folder of its own.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// Covers: [F-HIST-01][S-HIST-01] a fresh profile shows the empty state and every toolbar control exactly once
#[test]
fn a_fresh_profile_shows_the_empty_state_and_all_toolbar_controls() {
    run_test(&APP, &options(), "history_window", "empty", |s| {
        // 1. No rows, then the window
        reseed(s, &[]);
        open(s, false)?;
        // 2. The empty list text
        let tree = wait_node(s, "history", "s-hist-empty")?;
        // 3. Each control is drawn exactly once
        for id in [
            "s-hist-search",
            "s-hist-tool-advanced",
            "s-hist-tool-favorites",
            "s-hist-tool-stats",
            "s-hist-tool-import",
            "s-hist-tool-settings",
            "s-hist-list",
            "s-hist-preview",
        ] {
            assert_eq!(count(&tree, id), 1, "{id}");
        }
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-01][F-HIST-04] the Advanced button opens and closes the filter panel with every filter field
#[test]
fn the_advanced_toggle_opens_and_closes_the_filter_panel() {
    run_test(&APP, &options(), "history_window", "advanced", |s| {
        reseed(s, &[]);
        let tree = open(s, false)?;
        // 1. Closed at first
        assert_eq!(count(&tree, "s-hist-adv-name"), 0);
        press(s, "history", "s-hist-tool-advanced")?;
        // 2. Open with every field
        let tree = wait_node(s, "history", "s-hist-adv-name")?;
        // Each field is drawn exactly once
        for id in [
            "s-hist-adv-reset",
            "s-hist-adv-name",
            "s-hist-adv-url",
            "s-hist-adv-type-on",
            "s-hist-adv-host-on",
            "s-hist-adv-date-on",
        ] {
            assert_eq!(count(&tree, id), 1, "{id}");
        }
        // 3. A second click closes it
        press(s, "history", "s-hist-tool-advanced")?;
        wait_gone(s, "history", "s-hist-adv-name")?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-04] a file-name filter keeps its text and Reset clears it
#[test]
fn a_file_name_filter_is_kept_and_reset_clears_it() {
    run_test(&APP, &options(), "history_window", "name_filter", |s| {
        reseed(s, &[]);
        open(s, false)?;
        // 1. Open the panel and type a name
        press(s, "history", "s-hist-tool-advanced")?;
        wait_node(s, "history", "s-hist-adv-name")?;
        fill(s, "history", "s-hist-adv-name", "abc")?;
        let tree = s.client.inspect("history")?;
        assert_eq!(value_of(&tree, "s-hist-adv-name").as_deref(), Some("abc"));
        // 2. Reset empties it
        press(s, "history", "s-hist-adv-reset")?;
        let tree = s.client.inspect("history")?;
        assert_eq!(value_of(&tree, "s-hist-adv-name").unwrap_or_default(), "");
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-04] the date inputs are disabled until their checkbox is ticked
#[test]
fn filter_value_controls_are_disabled_until_their_checkbox_is_ticked() {
    run_test(&APP, &options(), "history_window", "disabled", |s| {
        reseed(s, &[]);
        open(s, false)?;
        // 1. The panel is open and the date field starts disabled
        press(s, "history", "s-hist-tool-advanced")?;
        let tree = wait_node(s, "history", "s-hist-adv-from")?;
        assert_eq!(enabled(&tree, "s-hist-adv-from"), Some(false));
        // 2. Ticking the date checkbox enables it
        press(s, "history", "s-hist-adv-date-on")?;
        let tree = s.client.inspect("history")?;
        assert_eq!(enabled(&tree, "s-hist-adv-from"), Some(true));
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-04][FS-17-08] the Favorites button toggles the favourites-only list on and off
#[test]
fn the_favorites_button_toggles_the_favourites_only_list() {
    run_test(&APP, &options(), "history_window", "favorites", |s| {
        // 1. Two rows, the second one is a favourite (newest first: fav.png, plain.png)
        let plain = write_file(s, "plain.png", Content::Png);
        let fav = write_file(s, "fav.png", Content::Png);
        reseed(
            s,
            &[
                item("plain.png", &plain, "2024-01-01T12:00:00", "Image"),
                sx_platform::history_db::HistoryItem {
                    tags: favorite(),
                    ..item("fav.png", &fav, "2024-01-02T12:00:00", "Image")
                },
            ],
        );
        open(s, false)?;
        expect_rows(s, "history", "s-hist-row-", &["fav.png", "plain.png"])?;
        // 2. On: only the favourite
        press(s, "history", "s-hist-tool-favorites")?;
        expect_rows(s, "history", "s-hist-row-", &["fav.png"])?;
        // 3. Off: both again
        press(s, "history", "s-hist-tool-favorites")?;
        expect_rows(s, "history", "s-hist-row-", &["fav.png", "plain.png"])?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-08][FS-17-04] Statistics opens a popup that Close dismisses
#[test]
fn stats_opens_and_closes() {
    run_test(&APP, &options(), "history_window", "stats", |s| {
        reseed(s, &[]);
        open(s, false)?;
        // 1. Open the popup
        press(s, "history", "s-hist-tool-stats")?;
        wait_node(s, "history", "s-hist-stats")?;
        // 2. Close it
        press(s, "history", "s-hist-stats-close")?;
        wait_gone(s, "history", "s-hist-stats")?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-09][FS-17-05] Import opens a popup with Browse, Import and Cancel; Cancel closes it
#[test]
fn import_opens_and_cancels() {
    run_test(&APP, &options(), "history_window", "import", |s| {
        reseed(s, &[]);
        open(s, false)?;
        // 1. Open the popup
        press(s, "history", "s-hist-tool-import")?;
        let tree = wait_node(s, "history", "s-hist-import")?;
        // 2. It offers browse, run and cancel
        for id in [
            "s-hist-import-browse",
            "s-hist-import-run",
            "s-hist-import-cancel",
        ] {
            assert_eq!(count(&tree, id), 1, "{id}");
        }
        // 3. Cancel closes it
        press(s, "history", "s-hist-import-cancel")?;
        wait_gone(s, "history", "s-hist-import")?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-10] Settings opens a popup that Done dismisses
#[test]
fn settings_opens_and_is_done() {
    run_test(&APP, &options(), "history_window", "settings", |s| {
        reseed(s, &[]);
        open(s, false)?;
        // 1. Open the popup
        press(s, "history", "s-hist-tool-settings")?;
        wait_node(s, "history", "s-hist-settings")?;
        // 2. Done closes it
        press(s, "history", "s-hist-settings-done")?;
        wait_gone(s, "history", "s-hist-settings")?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-10][FS-17-04] Derived from the original (a new form per open) and the `$TS` page lifetime, not a `$TS`
/// case: a reopened window starts with no search, no filter panel and no favourites filter unless remembering is on
#[test]
fn a_reopened_window_starts_clean() {
    run_test(&APP, &options(), "history_window", "reopen", |s| {
        let plain = write_file(s, "plain.png", Content::Png);
        let starred = write_file(s, "fav.png", Content::Png);
        reseed(
            s,
            &[
                item("plain.png", &plain, "2024-01-01T12:00:00", "Image"),
                HistoryItem {
                    tags: favorite(),
                    ..item("fav.png", &starred, "2024-01-02T12:00:00", "Image")
                },
            ],
        );
        open(s, false)?;
        // 1. Filter by text, open the panel and take the favourites only
        fill(s, "history", "s-hist-search", "plain")?;
        press(s, "history", "s-hist-tool-advanced")?;
        wait_node(s, "history", "s-hist-adv-name")?;
        press(s, "history", "s-hist-tool-favorites")?;
        // 2. Close the window through the job a second launch of the menu uses
        trigger_job(
            &mut s.client,
            "history.open_window",
            json!({ "image": false, "open": false }),
        )?;
        wait_for(Duration::from_secs(10), "the window closes", || {
            s.client.inspect("history").is_err().then_some(())
        })?;
        // 3. The new window shows both rows with an empty search, a closed panel and the favourites switch off
        let tree = open(s, false)?;
        assert_eq!(value_of(&tree, "s-hist-search").unwrap_or_default(), "");
        assert_eq!(count(&tree, "s-hist-adv-name"), 0);
        // The pressed state of the toolbar button is published as `selected`
        assert_eq!(
            node_in(&tree, "s-hist-tool-favorites").map(|n| n["selected"].clone()),
            Some(json!(false))
        );
        expect_rows(s, "history", "s-hist-row-", &["fav.png", "plain.png"])?;
        Ok(())
    })
    .unwrap();
}
