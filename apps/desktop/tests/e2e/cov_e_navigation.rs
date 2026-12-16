//! Port of `$TS` `apps/desktop/e2e/cov-e-navigation.test.ts` (S-SHELL-02, S-SHELL-03, F-UI-08): the navigation flyouts.
//!
//! Opening, replacing, hovering, the window blur and closing (Escape, a press outside) run against the real window,
//! driven by the channel's `ui.hoverId` and `ui.blur`. The Tools edit mode is a gap of R5-09; that case has no test
//! yet and is listed in `E2E-REPORT.md` with its `$TS` name.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::sync::OnceLock;
use sx_e2e_client::harness::when_idle;
use sx_e2e_client::screens::test_ids_in;
use sx_e2e_client::session::{FileSession, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

/// The app launch of this file.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// Covers: [S-SHELL-02][F-UI-08] a submenu's flyout lists its items; opening another row replaces it; Escape closes
#[test]
fn a_submenu_s_flyout_lists_its_items_opening_another_row_replaces_it_escape_closes() {
    run_test(&APP, &options(), "cov_e_navigation", "flyout", |s| {
        when_idle(&mut s.client)?;
        // 1. Capture: the flyout holds Fullscreen (PrintScreen) as an item
        s.client.click_id("s-main-nav-capture")?;
        let ids = test_ids_in(&s.client.inspect("main")?);
        assert!(ids.contains(&"s-main-menu-job-printscreen".to_owned()), "{ids:?}");
        // 2. Tools is another popup: the Capture items are gone (one popup at a time)
        s.client.click_id("s-main-nav-tools")?;
        let ids = test_ids_in(&s.client.inspect("main")?);
        assert!(ids.contains(&"s-shell-03".to_owned()));
        assert!(!ids.contains(&"s-main-menu-job-printscreen".to_owned()));
        // 3. Escape closes the open popup
        s.client.call("ui.key", json!({"key": "Escape"}))?;
        s.client.settle(std::time::Duration::from_secs(5))?;
        let ids = test_ids_in(&s.client.inspect("main")?);
        assert!(!ids.contains(&"s-shell-03".to_owned()), "{ids:?}");
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SHELL-03] the Tools grid has a cell per tool with its button; clicking outside closes the grid (the edit-mode switch step waits for the R5-09 edit mode)
#[test]
fn s_shell_03_the_tools_grid_has_a_cell_per_tool_with_its_button_clicking_outside_closes_the_grid() {
    run_test(&APP, &options(), "cov_e_navigation", "tools grid", |s| {
        when_idle(&mut s.client)?;
        s.client.click_id("s-main-nav-tools")?;
        let ids = test_ids_in(&s.client.inspect("main")?);
        // 1. The grid has a button per tool (Ruler is one) and more than ten of them
        assert!(ids.contains(&"s-shell-03".to_owned()));
        assert!(ids.contains(&"s-main-tool-job-ruler".to_owned()));
        let tools = ids.iter().filter(|id| id.starts_with("s-main-tool-job-")).count();
        assert!(tools > 10, "{tools} tool buttons");
        // 2. A press outside the rail and the grid (bottom right of the 900 × 720 window) closes it
        s.client.call("ui.click", json!({"x": 880.0, "y": 700.0}))?;
        s.client.settle(std::time::Duration::from_secs(5))?;
        let ids = test_ids_in(&s.client.inspect("main")?);
        assert!(!ids.contains(&"s-shell-03".to_owned()), "{ids:?}");
        Ok(())
    })
    .unwrap();
}

/// Opens the Tools flyout, clicks the row `row` and waits until the window `viewport` draws the widget `marker`.
fn tools_row_opens(row: &str, viewport: &str, marker: &str) {
    run_test(&APP, &options(), "cov_e_navigation", row, |s| {
        when_idle(&mut s.client)?;
        s.client.click_id("s-main-nav-tools")?;
        // 1. The row is drawn in the flyout
        let ids = test_ids_in(&s.client.inspect("main")?);
        assert!(ids.contains(&row.to_owned()), "{row} not in {ids:?}");
        // 2. The flyout is 80 % of the window high and scrolls (`max-height: 80vh`), so a row below the fold is scrolled into the card first
        for _ in 0..10 {
            let tree = s.client.inspect("main")?;
            let bounds = |id: &str| {
                sx_e2e_client::main_window::node_in(&tree, id)
                    .and_then(|n| n["bounds"].as_array().cloned())
                    .map(|b| b.iter().filter_map(|v| v.as_f64()).collect::<Vec<f64>>())
            };
            let (card, at) = (bounds("s-shell-03").expect("the flyout"), bounds(row).expect("the row"));
            // The row is inside the card once its bottom is above the card's bottom
            if at[3] <= card[3] {
                break;
            }
            // A wheel turn over the card moves the content up
            s.client.call(
                "ui.wheel",
                json!({ "x": (card[0] + card[2]) / 2.0, "y": (card[1] + card[3]) / 2.0, "dy": -300.0, "viewport": "main" }),
            )?;
            s.client.settle(std::time::Duration::from_secs(5))?;
        }
        // 3. A click on it opens the window of the tool
        s.client.click_id(row)?;
        sx_e2e_client::harness::wait_for(std::time::Duration::from_secs(15), marker, || {
            test_ids_in(&s.client.inspect(viewport).unwrap_or_default())
                .iter()
                .any(|id| id == marker)
                .then_some(())
        })
    })
    .unwrap();
}

/// Covers: [S-SHELL-03][UI-F-5-01] the Tools flyout row "Animated GIF maker" opens the GIF maker window
#[test]
fn ui_f_5_01_the_tools_flyout_row_animated_gif_maker_opens_the_gif_maker_window() {
    tools_row_opens("s-main-tool-tool-animatedgifmaker", "gif-maker", "gm-add");
}

/// Covers: [S-SHELL-03][UI-F-5-02] the Tools flyout row "Index folder" opens the Directory indexer window (the menu entry opens the window; only the hotkey job asks for a folder, `$TS` `menu-actions.ts:35`)
#[test]
fn ui_f_5_02_the_tools_flyout_row_index_folder_opens_the_directory_indexer_window() {
    tools_row_opens(
        "s-main-tool-job-indexfolder",
        "directory-indexer",
        "s-ix-generate",
    );
}

/// Covers: [S-SHELL-02][F-UI-08] with Capture open, hovering Tools closes it and opens the Tools grid; hovering a plain row closes the popup
#[test]
fn with_capture_open_hovering_tools_closes_it_and_opens_the_tools_grid_hovering_a_plain_row_closes_the_popup()
{
    run_test(&APP, &options(), "cov_e_navigation", "hover", |s| {
        when_idle(&mut s.client)?;
        // 1. Capture popup open
        s.client.click_id("s-main-nav-capture")?;
        assert!(test_ids_in(&s.client.inspect("main")?).contains(&"s-main-menu-job-printscreen".to_owned()));
        // 2. Hovering the Tools row (no click) swaps the popup
        s.client.hover_id("s-main-nav-tools")?;
        let ids = test_ids_in(&s.client.inspect("main")?);
        assert!(ids.contains(&"s-shell-03".to_owned()), "{ids:?}");
        assert!(!ids.contains(&"s-main-menu-job-printscreen".to_owned()));
        // 3. A plain row (not a submenu) has no popup: hovering it closes the grid
        s.client.hover_id("s-main-nav-about")?;
        let ids = test_ids_in(&s.client.inspect("main")?);
        assert!(!ids.contains(&"s-shell-03".to_owned()), "{ids:?}");
        Ok(())
    })
    .unwrap();
}

/// Covers: [S-SHELL-02][F-UI-08] without an open popup hovering opens nothing; the window blur closes an open popup
#[test]
fn without_an_open_popup_hovering_opens_nothing_the_window_blur_closes_an_open_popup() {
    run_test(&APP, &options(), "cov_e_navigation", "blur", |s| {
        when_idle(&mut s.client)?;
        // 1. Hover alone opens nothing
        s.client.hover_id("s-main-nav-tools")?;
        assert!(!test_ids_in(&s.client.inspect("main")?).contains(&"s-shell-03".to_owned()));
        // 2. Open Capture, then the window loses focus
        s.client.click_id("s-main-nav-capture")?;
        assert!(test_ids_in(&s.client.inspect("main")?).contains(&"s-main-menu-job-printscreen".to_owned()));
        s.client.blur()?;
        // The focus loss is handled on the next pass: wait for it before reading
        when_idle(&mut s.client)?;
        let ids = test_ids_in(&s.client.inspect("main")?);
        assert!(
            !ids.contains(&"s-main-menu-job-printscreen".to_owned()),
            "{ids:?}"
        );
        Ok(())
    })
    .unwrap();
}
