//! Helpers for the Image effects window (`image-effects` viewport) used by the R6-07 e2e cases.
use crate::client::Client;
use crate::editor::{WAIT, click};
use crate::screens::test_ids_in;
use crate::session::Session;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

/// The viewport of the window.
pub const VP: &str = "image-effects";

/// Every id the window draws now (empty when it is closed).
#[must_use]
pub fn ids(client: &mut Client) -> Vec<String> {
    client.inspect(VP).map(|t| test_ids_in(&t)).unwrap_or_default()
}

/// Waits until the window draws `id`.
pub fn wait_id(client: &mut Client, id: &str) -> Result<(), String> {
    let deadline = Instant::now() + WAIT;
    // Poll: the tree follows the drawn frame
    loop {
        // Found it
        if ids(client).iter().any(|i| i == id) {
            return Ok(());
        }
        // Out of time: say what the window shows instead
        if Instant::now() >= deadline {
            return Err(format!("`{id}` not drawn; the window shows {:?}", ids(client)));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Waits until the window no longer draws `id`.
pub fn wait_no_id(client: &mut Client, id: &str) -> Result<(), String> {
    let deadline = Instant::now() + WAIT;
    // Poll until the id is gone
    loop {
        // Gone
        if !ids(client).iter().any(|i| i == id) {
            return Ok(());
        }
        // Out of time
        if Instant::now() >= deadline {
            return Err(format!("`{id}` is still drawn"));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Resets the stored presets to one empty preset (`$TS` cov-d-image-effects `beforeEach`: `imageEffectPresets: []`,
/// `selectedImageEffectPreset: 0`). A fresh profile holds the original ShareX preset, whose effects change the size of the preview.
pub fn reset_presets(client: &mut Client) -> Result<(), String> {
    // An empty list is read as one empty preset, so the preview of the sample keeps its own size
    set_presets(client, json!([]))?;
    // The first preset is the selected one
    crate::editor::set_setting(
        client,
        "DefaultTaskSettings.ImageSettings.SelectedImageEffectPreset",
        json!(0),
    )
}

/// Opens the tool on a generated 720 × 480 picture (the Rust window has no built-in sample) and waits for its first preview.
/// The presets are reset first, so the first preview is the plain 720 × 480.
pub fn open_tool(s: &mut Session) -> Result<(), String> {
    // 1. One empty preset (see `reset_presets`); the window reads the presets when it opens
    reset_presets(&mut s.client)?;
    // 2. Open the window on the sample
    open_tool_sized(s, "720", "480")
}

/// Like `open_tool`, for a stored preset that changes the size of the first render.
pub fn open_tool_sized(s: &mut Session, width: &str, height: &str) -> Result<(), String> {
    // The sample picture the window renders its effects on
    let file = s.personal_folder.join("fx-sample.png");
    crate::editor::write_png(&file, 720, 480, [90, 140, 200, 255])?;
    s.client.call(
        "engine.execute",
        json!({"id": "effects.open", "params": {"file": file.to_string_lossy()}}),
    )?;
    // Wait for the window, then for the first render at the expected size
    wait_id(&mut s.client, "s-fx-01")?;
    wait_preview(&mut s.client, width, height)
}

/// Whether the window shows a text containing `needle`.
#[must_use]
pub fn has_text(client: &mut Client, needle: &str) -> bool {
    client
        .inspect(VP)
        .map(|t| crate::screens::texts_in(&t))
        .unwrap_or_default()
        .iter()
        .any(|t| t.contains(needle))
}

/// The size badge text of the preview (empty before the first render).
#[must_use]
pub fn preview_text(client: &mut Client) -> String {
    crate::editor::text_of(client, VP, "s-fx-preview-size")
}

/// Waits until the size badge reads `width` × `height`.
pub fn wait_preview(client: &mut Client, width: &str, height: &str) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(20);
    // Poll: the render runs off the UI thread
    loop {
        let text = preview_text(client);
        // The badge holds both numbers in order
        if text.contains(width) && text.contains(height) {
            return Ok(());
        }
        // Out of time
        if Instant::now() >= deadline {
            return Err(format!("preview is `{text}`, wanted {width} × {height}"));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Clicks `id` in the window and lets the frame settle.
pub fn press(client: &mut Client, id: &str) -> Result<(), String> {
    click(client, VP, id)?;
    client.settle(Duration::from_secs(5))
}

/// The node `id`, when drawn.
#[must_use]
pub fn node(client: &mut Client, id: &str) -> Option<Value> {
    crate::editor::node(client, VP, id)
}

/// Adds an effect of the first rows of the Add menu (the later rows are scrolled out of the tree) and waits until the list shows
/// `rows` effects.
pub fn add_effect(client: &mut Client, effect_id: &str, rows: usize) -> Result<(), String> {
    let id = format!("s-fx-add-{}", effect_id.replace('.', "").to_lowercase());
    let wanted = format!("s-fx-effect-{}", rows - 1);
    let deadline = Instant::now() + Duration::from_secs(30);
    // The menu rows are drawn a frame after the button press, and the first click may be swallowed: retry the whole gesture
    loop {
        // Open the menu only when it is closed (the button toggles it)
        if !ids(client).contains(&id) {
            press(client, "s-fx-effect-add")?;
        }
        std::thread::sleep(Duration::from_millis(400));
        // The row is there: click it
        if ids(client).contains(&id) {
            let _ = click(client, VP, &id);
            std::thread::sleep(Duration::from_millis(500));
        }
        // The effect is in the list: done
        if ids(client).contains(&wanted) {
            return Ok(());
        }
        // Out of time
        if Instant::now() >= deadline {
            return Err(format!(
                "`{id}` never added an effect; the window shows {:?}",
                ids(client)
            ));
        }
    }
}

/// Adds the effect of the Add menu whose row is `s-fx-add-<name>`, scrolling the menu until the row lies inside the window
/// (the menu is longer than the window); waits until the list shows `rows` effects.
pub fn add_effect_scrolled(client: &mut Client, effect_id: &str, rows: usize) -> Result<(), String> {
    let id = format!("s-fx-add-{}", effect_id.replace('.', "").to_lowercase());
    let wanted = format!("s-fx-effect-{}", rows - 1);
    let deadline = Instant::now() + Duration::from_secs(40);
    // The gesture repeats: the first click after a layout change can be swallowed
    loop {
        // Open the menu only when it is closed (the button toggles it)
        if !ids(client).contains(&id) {
            press(client, "s-fx-effect-add")?;
            std::thread::sleep(Duration::from_millis(400));
        }
        let tree = client.inspect(VP)?;
        let nodes = tree["nodes"].as_array().cloned().unwrap_or_default();
        let bounds = |n: &Value| {
            (0..4)
                .map(|i| n["bounds"][i].as_f64().unwrap_or(0.0))
                .collect::<Vec<_>>()
        };
        // The footer's Close button sits at the window's bottom edge, which gives the visible height
        let height = nodes
            .iter()
            .find(|n| n["id"] == "s-fx-close")
            .map_or(600.0, |n| bounds(n)[3]);
        let target = nodes.iter().find(|n| n["id"] == id.as_str());
        // The row is drawn: click it when it lies inside the window, else scroll toward it
        if let Some(target) = target {
            let b = bounds(target);
            // Inside the window with a margin: click
            if b[1] >= 40.0 && b[3] <= height - 40.0 {
                std::thread::sleep(Duration::from_millis(300));
                let _ = click(client, VP, &id);
                std::thread::sleep(Duration::from_millis(500));
            } else {
                // Any menu row inside the window anchors the wheel over the menu
                let anchor = nodes.iter().find(|n| {
                    n["id"].as_str().is_some_and(|i| i.starts_with("s-fx-add-")) && {
                        let a = bounds(n);
                        a[1] >= 40.0 && a[3] <= height - 40.0
                    }
                });
                // Rows above the window scroll down, rows below scroll up
                let dy = if b[1] < 40.0 { 150.0 } else { -150.0 };
                if let Some(anchor) = anchor {
                    let a = bounds(anchor);
                    client.call(
                        "ui.wheel",
                        json!({ "x": (a[0] + a[2]) / 2.0, "y": (a[1] + a[3]) / 2.0, "dy": dy, "viewport": VP }),
                    )?;
                }
                std::thread::sleep(Duration::from_millis(400));
            }
        }
        // The effect is in the list: done
        if ids(client).contains(&wanted) {
            return Ok(());
        }
        // Out of time
        if Instant::now() >= deadline {
            return Err(format!("`{id}` never added an effect"));
        }
    }
}

/// Stores presets (`DefaultTaskSettings.ImageSettings.ImageEffectPresets`, the settings' `{Name, Effects}` list) so the window opens on them.
pub fn set_presets(client: &mut Client, presets: Value) -> Result<(), String> {
    crate::editor::set_setting(
        client,
        "DefaultTaskSettings.ImageSettings.ImageEffectPresets",
        presets,
    )
}

/// A stored effect of the original's type name (e.g. `DrawBorder`) with its default properties.
#[must_use]
pub fn stored_effect(type_name: &str) -> Value {
    json!({ "$type": format!("ShareX.ImageEffectsLib.{type_name}, ShareX.ImageEffectsLib") })
}

/// The select that chooses the preset.
const PRESETS: &str = "s-fx-preset-select";

/// Opens the preset select, unless its rows are already on screen.
fn open_presets(client: &mut Client) -> Result<(), String> {
    let first = format!("{PRESETS}-opt-0");
    let deadline = Instant::now() + WAIT;
    // The first click after a layout change is often swallowed and the rows are drawn a frame late: repeat it
    while !ids(client).contains(&first) {
        click(client, VP, PRESETS)?;
        std::thread::sleep(Duration::from_millis(400));
        // Out of time
        if Instant::now() >= deadline {
            return Err("the preset list did not open".to_owned());
        }
    }
    Ok(())
}

/// The names the preset select offers, in order; the list is closed again afterwards.
pub fn preset_names(client: &mut Client) -> Result<Vec<String>, String> {
    open_presets(client)?;
    let prefix = format!("{PRESETS}-opt-");
    // Each row carries its position in its id; the tree may list them in any order
    let mut rows: Vec<(usize, String)> = crate::editor::nodes_with(client, VP, &prefix)
        .into_iter()
        .filter_map(|n| {
            let index = n["id"].as_str()?.strip_prefix(&prefix)?.parse::<usize>().ok()?;
            Some((index, n["label"].as_str().unwrap_or_default().to_owned()))
        })
        .collect();
    rows.sort();
    // Escape closes the list again, so later clicks reach the window
    client.call("ui.key", json!({ "key": "Escape", "viewport": VP }))?;
    client.settle(Duration::from_secs(5))?;
    Ok(rows.into_iter().map(|(_, name)| name).collect())
}

/// Picks preset `index` in the select.
pub fn select_preset(client: &mut Client, index: usize) -> Result<(), String> {
    open_presets(client)?;
    click(client, VP, &format!("{PRESETS}-opt-{index}"))?;
    client.settle(Duration::from_secs(5))
}

/// Opens the select `id` and picks its row number `index`, retrying until the shown text changes.
pub fn choose(client: &mut Client, id: &str, index: usize) -> Result<(), String> {
    let before = crate::editor::text_of(client, VP, id);
    let row = format!("{id}-opt-{index}");
    let deadline = Instant::now() + WAIT;
    // The first click after a layout change is often swallowed and the rows are drawn a frame late: repeat the gesture
    loop {
        // Open the list only when it is closed (the select toggles)
        if !ids(client).contains(&row) {
            click(client, VP, id)?;
        }
        std::thread::sleep(Duration::from_millis(400));
        // The row is there: pick it
        if ids(client).contains(&row) {
            let _ = click(client, VP, &row);
            std::thread::sleep(Duration::from_millis(400));
        }
        // The select shows another value now: done
        if crate::editor::text_of(client, VP, id) != before {
            return Ok(());
        }
        // Out of time
        if Instant::now() >= deadline {
            return Err(format!("select `{id}` stayed `{before}`"));
        }
    }
}
