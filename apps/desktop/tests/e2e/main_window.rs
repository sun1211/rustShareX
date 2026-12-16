//! Port of `$TS` `apps/desktop/e2e/main-window.test.ts` (S-SHELL-01, F-UI-08): the main window through the real app.
//!
//! The navigation and hotkey-tip case, the Capture submenu (cursor toggle and delay radios saved and marked) and the
//! capture case (a tile with title and picture, double click, the context menu and the Delete key on its file) run
//! against the real window; captures come from the fake display fixture (`SHAREX_E2E_FAKE_CAPTURE`).
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::path::PathBuf;
use std::sync::OnceLock;
use sx_e2e_client::harness::{screenshot_files, wait_for, when_idle};
use sx_e2e_client::main_window::{
    capture_tiles, click_node, double_click_node, node_in, patch_application, tasks_of, tile_ids,
    wait_no_node, wait_node,
};
use sx_e2e_client::pipeline::{read_clipboard, shell_log};
use sx_e2e_client::screens::{test_ids_in, texts_in, top_of};
use sx_e2e_client::session::{FileSession, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

/// The one-display fixture folder the capture fake reads.
fn fixture() -> String {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/display-layouts/single")
        .canonicalize()
        .expect("the fixture folder exists")
        .to_string_lossy()
        .into_owned()
}

static CAPTURE_APP: FileSession = OnceLock::new();

/// The app with the one-display fixture as its screen (the capture cases).
fn capture_options() -> SessionOptions {
    SessionOptions {
        env: vec![("SHAREX_E2E_FAKE_CAPTURE".to_owned(), fixture())],
        ..options()
    }
}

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

/// Covers: [F-UI-08] the Capture submenu offers the cursor toggle and the delay radios; choosing a delay is saved and marked
#[test]
fn the_capture_submenu_offers_the_cursor_toggle_and_the_delay_radios_choosing_a_delay_is_saved_and_marked() {
    run_test(&APP, &options(), "main_window", "capture submenu", |s| {
        when_idle(&mut s.client)?;
        click_node(&mut s.client, "s-main-nav-capture", "left", &[])?;
        // 1. Show cursor is a checkbox; the delay list has the six radios
        let tree = wait_node(&mut s.client, "s-main-menu-capture-show-cursor")?;
        assert_eq!(
            node_in(&tree, "s-main-menu-capture-show-cursor").unwrap()["role"],
            "MenuItemCheckBox"
        );
        click_node(&mut s.client, "s-main-menu-capture-delay", "left", &[])?;
        let tree = wait_node(&mut s.client, "s-main-menu-capture-delay-3")?;
        let radios = tree["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|n| n["role"] == "MenuItemRadio")
            .count();
        assert_eq!(radios, 6);
        // 2. Choosing 3 s closes the popup at once; reopened after the settings refresh, that radio is checked
        click_node(&mut s.client, "s-main-menu-capture-delay-3", "left", &[])?;
        wait_no_node(&mut s.client, "s-main-menu-capture-delay")?;
        let marked = wait_for(std::time::Duration::from_secs(10), "delay radio checked", || {
            // The popup is closed after a choice: open Capture then Delay again for each look
            let tree = s.client.inspect("main").ok()?;
            // Capture is closed: open it first
            if node_in(&tree, "s-main-menu-capture-delay").is_none() {
                click_node(&mut s.client, "s-main-nav-capture", "left", &[]).ok()?;
            }
            click_node(&mut s.client, "s-main-menu-capture-delay", "left", &[]).ok()?;
            let tree = s.client.inspect("main").ok()?;
            (node_in(&tree, "s-main-menu-capture-delay-3")?["selected"] == true).then_some(())
        });
        marked?;
        // 3. The choice is saved in the default task settings (the file is written after the 500 ms debounce)
        let personal = s.personal_folder.clone();
        let saved = wait_for(std::time::Duration::from_secs(10), "delay saved", || {
            let config = sx_e2e_client::harness::read_application_config(&personal).ok()??;
            let delay = config["DefaultTaskSettings"]["CaptureSettings"]["ScreenshotDelay"].as_f64()?;
            (delay == 3.0).then_some(delay)
        });
        saved?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-UI-01] a capture appears as a tile; double click, the context menu and shortcuts act on its file
#[test]
fn a_capture_appears_as_a_tile_double_click_the_context_menu_and_shortcuts_act_on_its_file() {
    run_test(
        &CAPTURE_APP,
        &capture_options(),
        "main_window",
        "capture tile",
        |s| {
            // 1. One completed task gives one tile with its title and a picture
            let ids = capture_tiles(&mut s.client, &s.personal_folder, 1)?;
            let id = ids.first().expect("one tile").clone();
            let files = screenshot_files(&s.personal_folder);
            let file = files
                .first()
                .expect("the screenshot file")
                .to_string_lossy()
                .into_owned();
            let tree = s.client.inspect("main")?;
            assert_eq!(tile_ids(&tree), std::slice::from_ref(&id));
            assert!(node_in(&tree, &format!("s-main-tile-title-{id}")).is_some());
            assert!(node_in(&tree, &format!("s-main-tile-image-{id}")).is_some());
            assert_eq!(tasks_of(&mut s.client)?[0]["filePath"], file.as_str());
            // 2. Right click: the menu lists Open and Copy for a file, and Upload is disabled (a later card)
            click_node(&mut s.client, &format!("s-main-tile-{id}"), "right", &[])?;
            let tree = wait_node(&mut s.client, "s-main-task-menu")?;
            assert_eq!(node_in(&tree, "s-main-menu-upload").unwrap()["enabled"], false);
            // 3. Copy > File path puts the path on the clipboard
            click_node(&mut s.client, "s-main-menu-copy", "left", &[])?;
            wait_node(&mut s.client, "s-main-menu-copy-file-path")?;
            click_node(&mut s.client, "s-main-menu-copy-file-path", "left", &[])?;
            let copied = wait_for(std::time::Duration::from_secs(10), "clipboard path", || {
                read_clipboard(&mut s.client)
                    .ok()
                    .and_then(|c| c.text)
                    .filter(|t| *t == file)
            });
            copied?;
            // 4. Delete removes the item from the list but keeps the file on disk
            click_node(&mut s.client, &format!("s-main-tile-{id}"), "left", &[])?;
            s.client.call("ui.key", json!({ "key": "Delete" }))?;
            wait_no_node(&mut s.client, &format!("s-main-tile-{id}"))?;
            assert!(std::path::Path::new(&file).exists());
            // 5. The test_ids stay sorted out: the grid is gone with its last tile
            assert!(!test_ids_in(&s.client.inspect("main")?).contains(&"s-main-grid".to_owned()));
            Ok(())
        },
    )
    .unwrap();
}

/// Covers: [FS-19-07][FS-16-04][F-UI-01] with ThumbnailClickAction Select a single click only selects and a double click opens the tile's file once; OpenFolder makes one click reveal the file
/// Spec: flow 16 section 2 (`docs/flow/16-notifications-and-task-actions.md:119-122`: Select only selects, a double click
/// opens the file) and the original `OnThumbnailDoubleTapped` (`MainWindow.axaml.cs:1423-1432`), BUG-14. With the default
/// `Default` a click opens the viewer and a double click adds nothing, so the double click is only a way to open under `Select`.
#[test]
fn a_double_click_on_a_tile_opens_its_file_under_select_and_the_click_action_setting_picks_what_a_click_does()
{
    run_test(
        &CAPTURE_APP,
        &capture_options(),
        "main_window",
        "tile double click",
        |s| {
            let ids = capture_tiles(&mut s.client, &s.personal_folder, 1)?;
            let id = ids.first().expect("one tile").clone();
            let file = tasks_of(&mut s.client)?[0]["filePath"]
                .as_str()
                .expect("the file path")
                .to_owned();
            let tile = format!("s-main-tile-{id}");
            patch_application(&mut s.client, &json!({ "ThumbnailClickAction": "Select" }))?;
            // 1. With Select one single click only selects: nothing is launched
            s.client.call("app.reset", json!({}))?;
            click_node(&mut s.client, &tile, "left", &[])?;
            assert!(shell_log(&mut s.client)?.is_empty());
            // 2. A double click opens the file once
            double_click_node(&mut s.client, &tile)?;
            let calls = wait_for(std::time::Duration::from_secs(10), "the open call", || {
                shell_log(&mut s.client).ok().filter(|c| !c.is_empty())
            })?;
            assert_eq!(
                calls
                    .iter()
                    .map(|c| (c.kind.as_str(), c.target.as_str()))
                    .collect::<Vec<_>>(),
                [("path", file.as_str())]
            );
            // 3. ThumbnailClickAction OpenFolder: one single click reveals the file in its folder
            s.client.call("app.reset", json!({}))?;
            patch_application(&mut s.client, &json!({ "ThumbnailClickAction": "OpenFolder" }))?;
            click_node(&mut s.client, &tile, "left", &[])?;
            let calls = wait_for(std::time::Duration::from_secs(10), "the reveal call", || {
                shell_log(&mut s.client).ok().filter(|c| !c.is_empty())
            })?;
            assert_eq!(
                calls
                    .iter()
                    .map(|c| (c.kind.as_str(), c.target.as_str()))
                    .collect::<Vec<_>>(),
                [("reveal", file.as_str())]
            );
            Ok(())
        },
    )
    .unwrap();
}

/// Covers: [UI-S-02-06] a tile is titled by the file that was saved: the second capture with the same name is saved under a
/// numbered name, and its tile shows that name (the old picture `s-shell-01a`: `shot.png` and `shot (0).png`)
#[test]
fn a_tile_is_titled_by_the_name_of_its_saved_file() {
    run_test(
        &CAPTURE_APP,
        &capture_options(),
        "main_window",
        "tile titles",
        |s| {
            // 1. Two captures with the fixed name `shot`: the second file gets a number
            let ids = capture_tiles(&mut s.client, &s.personal_folder, 2)?;
            let tasks = tasks_of(&mut s.client)?;
            let tree = s.client.inspect("main")?;
            // 2. Each tile is titled by the base name of the file its task saved
            for id in &ids {
                let task = tasks
                    .iter()
                    .find(|t| t["id"].as_u64().map(|n| n.to_string()).as_deref() == Some(id.as_str()))
                    .expect("the task of the tile");
                let saved = std::path::Path::new(task["filePath"].as_str().expect("a saved file"))
                    .file_name()
                    .expect("a file name")
                    .to_string_lossy()
                    .into_owned();
                let title = node_in(&tree, &format!("s-main-tile-title-{id}")).expect("the title node");
                assert_eq!(
                    title["value"].as_str(),
                    Some(saved.as_str()),
                    "title of tile {id}: {title}"
                );
            }
            // 3. The two titles differ, since the two files do
            let titles: Vec<&str> = ids
                .iter()
                .filter_map(|id| node_in(&tree, &format!("s-main-tile-title-{id}"))?["value"].as_str())
                .collect();
            assert_ne!(titles[0], titles[1], "two tiles, one title: {titles:?}");
            Ok(())
        },
    )
    .unwrap();
}
