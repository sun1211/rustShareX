//! Main window helpers of the E2E suites (`$TS` `support/harness.ts`: `mainPage`, `tasksOf`, `patchSettings`, the tile
//! locators): read the task list, find a tile or a menu row by its accessibility id and click it with the real pointer.
//!
//! The main window is the egui viewport `main`; a tile is the node `s-main-tile-<task id>` and its parts carry the
//! same id after their own prefix (`s-main-tile-title-<id>`, `s-main-tile-image-<id>`, ...).

use crate::client::Client;
use crate::harness::{trigger_job, wait_for};
use crate::pipeline::{capture_with, close_pipeline_windows, configure_pipeline};
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;

/// The slice of `state.inspect` that holds the task rows (`$TS` `tasksOf`).
const TASK_LIST: &str = "sx_contracts::shared::task_list::TaskList";

/// The rows of the task list, oldest first: `{id, name, phase, percent, filePath, ...}`.
pub fn tasks_of(client: &mut Client) -> Result<Vec<Value>, String> {
    let state = client.call("state.inspect", json!({}))?;
    Ok(state["slices"][TASK_LIST]["rows"]
        .as_array()
        .cloned()
        .unwrap_or_default())
}

/// The node with this accessibility id in an inspect reply.
pub fn node_in<'a>(tree: &'a Value, id: &str) -> Option<&'a Value> {
    tree["nodes"]
        .as_array()?
        .iter()
        .find(|n| n["id"].as_str() == Some(id))
}

/// The ids of the tiles in the grid, in the order they are drawn: top to bottom, then left to right. The reply of `ui.inspect`
/// lists the nodes in no particular order, so the position of each tile decides, not its place in the list.
pub fn tile_ids(tree: &Value) -> Vec<String> {
    let mut tiles: Vec<(f64, f64, String)> = tree["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|node| {
            let id = node["id"].as_str()?.strip_prefix("s-main-tile-")?;
            // A tile id is the task number; the title, picture and badges start with a word
            if id.is_empty() || !id.chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
            // The tile's top-left corner, as the drawn position
            let bounds = node["bounds"].as_array()?;
            Some((bounds.get(1)?.as_f64()?, bounds.first()?.as_f64()?, id.to_owned()))
        })
        .collect();
    // Rows first (top), then the columns of a row (left)
    tiles.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    tiles.into_iter().map(|(_, _, id)| id).collect()
}

/// The ids of the selected tiles (`$TS` `selectedIds`).
pub fn selected_ids(tree: &Value) -> Vec<String> {
    tile_ids(tree)
        .into_iter()
        .filter(|id| node_in(tree, &format!("s-main-tile-{id}")).is_some_and(|n| n["selected"] == true))
        .collect()
}

/// The rows of the first popup column of the main window, top to bottom, without the `s-main-menu-` prefix and without
/// the dividers: what the user reads down the menu. The rows of a nested popup sit in a column to the right of it.
pub fn menu_rows(tree: &Value) -> Vec<String> {
    // Each row with its left and top edge
    let rows: Vec<(f64, f64, String)> = tree["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|n| {
            let id = n["id"].as_str()?.strip_prefix("s-main-menu-")?;
            // A divider has no label to read
            (!id.starts_with("sep")).then(|| {
                (
                    n["bounds"][0].as_f64().unwrap_or(0.0),
                    n["bounds"][1].as_f64().unwrap_or(0.0),
                    id.to_owned(),
                )
            })
        })
        .collect();
    // The first column is the leftmost one
    let left = rows.iter().map(|r| r.0).fold(f64::INFINITY, f64::min);
    let mut first: Vec<(f64, f64, String)> = rows.into_iter().filter(|r| (r.0 - left).abs() < 1.0).collect();
    first.sort_by(|a, b| a.1.total_cmp(&b.1));
    first.into_iter().map(|r| r.2).collect()
}

/// The centre of a node's bounds, or an error naming the id.
pub fn center_of(tree: &Value, id: &str) -> Result<(f64, f64), String> {
    let node = node_in(tree, id).ok_or_else(|| format!("no node with id `{id}`"))?;
    let b = &node["bounds"];
    let (x0, y0, x1, y1) = (
        b[0].as_f64().ok_or("no bounds")?,
        b[1].as_f64().ok_or("no bounds")?,
        b[2].as_f64().ok_or("no bounds")?,
        b[3].as_f64().ok_or("no bounds")?,
    );
    Ok(((x0 + x1) / 2.0, (y0 + y1) / 2.0))
}

/// Clicks the middle of the node `id` of the main window with `button` (`left`, `right`, `middle`) and `modifiers`
/// held, then waits for the app to settle (Playwright `locator.click({ button, modifiers })`).
pub fn click_node(client: &mut Client, id: &str, button: &str, modifiers: &[&str]) -> Result<(), String> {
    let (x, y) = center_of(&client.inspect("main")?, id)?;
    client.call(
        "ui.click",
        json!({ "x": x, "y": y, "button": button, "modifiers": modifiers }),
    )?;
    client.settle(Duration::from_secs(5))
}

/// Double-clicks the middle of the node `id` of the main window with the left button, then waits for the app to settle
/// (Playwright `locator.dblclick()`). egui counts presses that follow each other within 0.3 s as a double and then a
/// triple click, and a triple click is no double click, so the pointer first stays quiet for twice that time.
pub fn double_click_node(client: &mut Client, id: &str) -> Result<(), String> {
    std::thread::sleep(Duration::from_millis(700));
    let (x, y) = center_of(&client.inspect("main")?, id)?;
    client.call(
        "ui.click",
        json!({ "x": x, "y": y, "button": "left", "double": true }),
    )?;
    client.settle(Duration::from_secs(5))
}

/// Polls the main window until the node `id` exists (`locator.waitFor`).
pub fn wait_node(client: &mut Client, id: &str) -> Result<Value, String> {
    wait_for(Duration::from_secs(15), &format!("node {id}"), || {
        let tree = client.inspect("main").ok()?;
        // The node is there: hand the tree back for the caller to read
        let found = node_in(&tree, id).is_some();
        found.then_some(tree)
    })
}

/// Polls the main window until the node `id` is gone.
pub fn wait_no_node(client: &mut Client, id: &str) -> Result<(), String> {
    wait_for(Duration::from_secs(15), &format!("no node {id}"), || {
        let tree = client.inspect("main").ok()?;
        node_in(&tree, id).is_none().then_some(())
    })
}

/// Sets application settings, one `settings.set` per top-level key of `patch` (`$TS` `patchSettings(app, "application", …)`
/// with its keys in the document's own casing), then waits for a frame so the windows read the new values.
pub fn patch_application(client: &mut Client, patch: &Value) -> Result<(), String> {
    // Each key is its own edit; a nested object is one value
    for (path, value) in patch.as_object().into_iter().flatten() {
        trigger_job(
            client,
            "settings.set",
            json!({ "section": "application", "path": path, "value": value }),
        )?;
    }
    client.settle(Duration::from_secs(5))
}

/// Captures the screen `count` times (the fake display of the session) and returns the task ids in capture order, once
/// every task completed and its tile is in the grid (`$TS` `capture(count)` of the shell-main-window suite).
pub fn capture_tiles(client: &mut Client, personal: &Path, count: usize) -> Result<Vec<String>, String> {
    // The tiles of an earlier test are gone (`$TS` clears the grid before each test), so the count is this test's own
    close_pipeline_windows(client)?;
    configure_pipeline(client, personal, &json!({}))?;
    // One capture at a time so the order is stable
    for _ in 0..count {
        capture_with(client, "SaveImageToFile")?;
    }
    let ids = wait_for(Duration::from_secs(20), "captured tasks", || {
        let list = tasks_of(client).ok()?;
        let done = list.len() >= count && list.iter().all(|t| t["phase"] == "completed");
        done.then(|| {
            list.iter()
                .filter_map(|t| t["id"].as_u64().map(|n| n.to_string()))
                .collect::<Vec<_>>()
        })
    })?;
    // Each tile has its picture before the test goes on
    for id in &ids {
        wait_node(client, &format!("s-main-tile-image-{id}"))?;
    }
    Ok(ids)
}
