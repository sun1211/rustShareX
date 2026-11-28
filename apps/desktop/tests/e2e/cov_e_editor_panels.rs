//! Port of `$TS` `cov-e-editor-panels` e2e (coverage wave E): the effects browser (groups, right-click menu, parameter dialog,
//! scrim), the operation dialogs reached from it and the pickers' header controls. Cases that are not ported yet are ignored
//! placeholders.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::time::Duration;
use sx_e2e_client::Session;
use sx_e2e_client::editor::{
    answer_dialog, blank, check, click_ed, click_image, click_scrolled, click_scrolled_with, fill,
    fill_number, ids, node, nodes_with, nudge, num, probe, run, select_tool, text_of, texts, wait_id,
    wait_no_id, wait_probe, wait_text, write_block_png, write_png,
};

/// The app under test.
const APP: &str = env!("CARGO_BIN_EXE_sharex-desktop");

/// Opens the effects browser (when it is not showing) and waits for its first item.
fn open_browser(s: &mut Session) -> Result<(), String> {
    // The browser is open already when an item is drawn
    if !ids(&mut s.client).iter().any(|i| i.starts_with("fx-item-")) {
        click_ed(&mut s.client, "tb-ImageEffects")?;
    }
    wait_id(&mut s.client, "fx-item-adjustments-invert")
}

/// The number a field of the editor window holds.
fn field(s: &mut Session, id: &str) -> f64 {
    let n = node(&mut s.client, "editor", id).unwrap_or(Value::Null);
    // The number box publishes its value as `numeric`; the text form is the fallback
    n["numeric"]
        .as_f64()
        .or_else(|| n["value"].as_str().and_then(|v| v.parse().ok()))
        .unwrap_or(f64::NAN)
}

/// Waits until the field `id` holds `want`.
fn wait_field(s: &mut Session, id: &str, want: f64) -> Result<(), String> {
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    // The tree lags the frame: poll until the number shows
    while std::time::Instant::now() < deadline {
        // Found
        if (field(s, id) - want).abs() < 0.5 {
            return Ok(());
        }
        nudge(&mut s.client);
        std::thread::sleep(Duration::from_millis(150));
    }
    Err(format!("{id} holds {}, wanted {want}", field(s, id)))
}

/// Waits until the text of the menu row `id` reads `want`.
fn wait_row(s: &mut Session, id: &str, want: &str) -> Result<(), String> {
    wait_id(&mut s.client, id)?;
    let got = text_of(&mut s.client, "editor", id);
    check(got == want, || format!("{id} reads {got:?}, wanted {want:?}"))
}

/// Covers: [F-ED-27][S-ED-07] lists the groups; right click adds / removes a favourite and removes a Recent entry
#[test]
fn lists_the_groups_right_click_adds_removes_a_favourite_and_removes_a_recent_entry() {
    run(APP, |s| {
        blank(s, 600, 400)?;
        open_browser(s)?;
        // 1. Recent, Favorites and the categories are groups
        let shown = texts(&mut s.client);
        // Each group header is drawn
        for group in [
            "Recent",
            "Favorites",
            "Adjustments",
            "Manipulations",
            "Drawings",
            "Filters",
        ] {
            check(shown.iter().any(|t| t == group), || {
                format!("no group {group}: {shown:?}")
            })?;
        }
        // 2. Right click on an adjustment: "Add to Favorites" only (it is not in Recent yet)
        click_scrolled_with(&mut s.client, "fx-item-adjustments-invert", true)?;
        wait_row(s, "fx-menu-favorite", "Add to Favorites")?;
        check(
            !ids(&mut s.client).contains(&"fx-menu-remove-recent".to_owned()),
            || "Remove from Recent offered too early".into(),
        )?;
        // 3. Adding puts it into the Favorites group and the options
        click_ed(&mut s.client, "fx-menu-favorite")?;
        wait_no_id(&mut s.client, "fx-menu-favorite")?;
        wait_probe(&mut s.client, "invert is a favourite", |p| {
            p["favoriteEffects"]
                .as_array()
                .is_some_and(|f| f.iter().any(|e| e == "invert"))
        })?;
        wait_id(&mut s.client, "fx-item-favorites-invert")?;
        // 4. The same entry now reads "Remove from Favorites"; choosing it takes the effect out again
        click_scrolled_with(&mut s.client, "fx-item-favorites-invert", true)?;
        wait_row(s, "fx-menu-favorite", "Remove from Favorites")?;
        click_ed(&mut s.client, "fx-menu-favorite")?;
        wait_no_id(&mut s.client, "fx-item-favorites-invert")?;
        // 5. Applying Invert lists it under Recent; there the menu also offers "Remove from Recent"
        click_scrolled(&mut s.client, "fx-item-adjustments-invert")?;
        wait_id(&mut s.client, "fx-item-recent-invert")?;
        click_scrolled_with(&mut s.client, "fx-item-recent-invert", true)?;
        wait_row(s, "fx-menu-remove-recent", "Remove from Recent")?;
        click_ed(&mut s.client, "fx-menu-remove-recent")?;
        wait_no_id(&mut s.client, "fx-item-recent-invert")?;
        let state = probe(&mut s.client)?;
        check(
            !state["recentEffects"]
                .as_array()
                .is_some_and(|r| r.iter().any(|e| e == "invert")),
            || format!("recent still lists invert: {}", state["recentEffects"]),
        )
    });
}

/// Covers: [F-ED-27][S-ED-07] an effect with parameters opens the dialog with its controls over a modal scrim; a click on the scrim cancels
#[test]
fn an_effect_with_parameters_opens_the_dialog_with_its_controls_over_a_modal_scrim_a_click_on_the_scrim_cancels()
 {
    run(APP, |s| {
        blank(s, 600, 400)?;
        open_browser(s)?;
        let before = num(&probe(&mut s.client)?, "undoCount");
        // 1. Brightness has an amount slider: the dialog shows it in the parameter list
        click_scrolled(&mut s.client, "fx-item-adjustments-brightness")?;
        wait_id(&mut s.client, "fx-param-amount")?;
        // 2. A press on the scrim itself (outside the dialog) cancels: nothing was applied
        s.client
            .call("ui.click", json!({ "x": 5.0, "y": 5.0, "viewport": "editor" }))?;
        wait_no_id(&mut s.client, "fx-param-amount")?;
        check(num(&probe(&mut s.client)?, "undoCount") == before, || {
            "the scrim click applied the effect".into()
        })?;
        // 3. Apply from a reopened dialog does change the history
        click_scrolled(&mut s.client, "fx-item-adjustments-brightness")?;
        wait_id(&mut s.client, "fx-apply")?;
        click_ed(&mut s.client, "fx-apply")?;
        wait_probe(&mut s.client, "applied", |p| num(p, "undoCount") == before + 1.0).map(|_| ())
    });
}

/// Covers: [F-ED-27][S-ED-07] the Manipulations panel of the old design is not mounted: operations run from the effects browser
#[test]
fn the_manipulations_panel_of_the_old_design_is_not_mounted_operations_run_from_the_effects_browser() {
    run(APP, |s| {
        blank(s, 600, 400)?;
        open_browser(s)?;
        // The standalone operations sidebar of the old design has no widget: only the browser is drawn
        let shown = ids(&mut s.client);
        check(
            !shown
                .iter()
                .any(|i| i == "operations-panel" || i.starts_with("op-rotate-cw-button")),
            || format!("the old operations panel is mounted: {shown:?}"),
        )?;
        // The manipulation items run from the browser
        check(
            shown.iter().any(|i| i.starts_with("fx-item-manipulations-")),
            || "the browser lists no manipulations".into(),
        )
    });
}

/// Covers: [F-ED-26][S-ED-07] Resize image: keep-ratio ties height to width, off decouples them; Cancel changes nothing
#[test]
fn resize_image_keep_ratio_ties_height_to_width_off_decouples_them_cancel_changes_nothing() {
    run(APP, |s| {
        blank(s, 600, 400)?;
        open_browser(s)?;
        click_scrolled(&mut s.client, "fx-item-manipulations-resize_image")?;
        wait_id(&mut s.client, "op-width")?;
        // 1. Keep ratio is on: width 300 gives height 200 (600 x 400)
        let keep = node(&mut s.client, "editor", "op-keep-ratio").unwrap_or(Value::Null);
        check(keep["toggled"] == "True", || {
            format!("keep ratio is not on: {keep}")
        })?;
        fill_number(&mut s.client, "op-width", "300")?;
        wait_field(s, "op-height", 200.0)?;
        // 2. Keep ratio off: a new height leaves the width alone
        click_ed(&mut s.client, "op-keep-ratio")?;
        fill_number(&mut s.client, "op-height", "50")?;
        wait_field(s, "op-height", 50.0)?;
        wait_field(s, "op-width", 300.0)?;
        // 3. Cancel closes the dialog and keeps the picture
        click_ed(&mut s.client, "op-cancel")?;
        wait_no_id(&mut s.client, "op-width")?;
        let state = probe(&mut s.client)?;
        check(
            (num(&state, "width"), num(&state, "height")) == (600.0, 400.0),
            || format!("the picture changed: {state}"),
        )
    });
}

/// Covers: [F-ED-26][S-ED-07] Resize canvas: the side fields and the colour grow the canvas
#[test]
fn resize_canvas_the_side_fields_and_the_colour_grow_the_canvas() {
    run(APP, |s| {
        blank(s, 600, 400)?;
        open_browser(s)?;
        click_scrolled(&mut s.client, "fx-item-manipulations-resize_canvas")?;
        wait_id(&mut s.client, "op-top")?;
        // 1. Four sides and the background colour picker
        check(ids(&mut s.client).contains(&"op-background".to_owned()), || {
            "no background colour picker".into()
        })?;
        // Each side takes its number
        for (id, value) in [
            ("op-top", "10"),
            ("op-left", "20"),
            ("op-bottom", "30"),
            ("op-right", "40"),
        ] {
            fill_number(&mut s.client, id, value)?;
        }
        // 2. Apply: 600 + 20 + 40 by 400 + 10 + 30
        let sides: Vec<f64> = ["op-top", "op-left", "op-bottom", "op-right"]
            .iter()
            .map(|i| field(s, i))
            .collect();
        check(sides == [10.0, 20.0, 30.0, 40.0], || {
            format!("the sides hold {sides:?}")
        })?;
        click_ed(&mut s.client, "op-apply")?;
        wait_probe(&mut s.client, "the canvas grew", |p| {
            (num(p, "width"), num(p, "height")) == (660.0, 440.0)
        })
        .map(|_| ())
    });
}

/// Covers: [F-ED-26][S-ED-07] Rotate custom angle: the angle and the resize-to-fit switch decide the new size
#[test]
fn rotate_custom_angle_the_angle_and_the_resize_to_fit_switch_decide_the_new_size() {
    run(APP, |s| {
        blank(s, 600, 400)?;
        open_browser(s)?;
        click_scrolled(&mut s.client, "fx-item-manipulations-rotate_custom_angle")?;
        wait_id(&mut s.client, "op-angle")?;
        // 1. The defaults: 15 degrees and resize to fit
        wait_field(s, "op-angle", 15.0)?;
        let fit = node(&mut s.client, "editor", "op-auto-resize").unwrap_or(Value::Null);
        check(fit["toggled"] == "True", || {
            format!("resize to fit is not on: {fit}")
        })?;
        // 2. 90 degrees with the resize on swaps width and height
        fill_number(&mut s.client, "op-angle", "90")?;
        wait_field(s, "op-angle", 90.0)?;
        // The first click on Apply can be swallowed by the dialog's relayout: click until the picture turns
        sx_e2e_client::editor::click_until(&mut s.client, "op-apply", |p| {
            (num(p, "width"), num(p, "height")) == (400.0, 600.0)
        })
        .map(|_| ())
    });
}

/// Covers: [F-ED-26][S-ED-07] Auto crop: the tolerance slider is in the dialog; Apply crops the uniform border
#[test]
fn auto_crop_the_tolerance_slider_is_in_the_dialog_apply_crops_the_uniform_border() {
    run(APP, |s| {
        // 1. A white picture with a red 200 x 100 block, which is what auto crop keeps
        let file = s.personal_folder.join("editor-source").join("block.png");
        write_block_png(&file, (600, 400), (100, 100, 200, 100))?;
        sx_e2e_client::editor::open_file(s, &file, 600, 400)?;
        open_browser(s)?;
        click_scrolled(&mut s.client, "fx-item-manipulations-auto_crop_image")?;
        wait_id(&mut s.client, "op-tolerance")?;
        // 2. Apply crops the white border: 200 x 100 stay
        click_ed(&mut s.client, "op-apply")?;
        wait_probe(&mut s.client, "cropped", |p| {
            (num(p, "width"), num(p, "height")) == (200.0, 100.0)
        })
        .map(|_| ())
    });
}

/// Covers: [F-ED-15][S-ED-05][S-ED-06] the emoji summary follows the search and the group; the insert dialog closes with its X
#[test]
fn the_emoji_summary_follows_the_search_and_the_group_the_insert_dialog_closes_with_its_x() {
    run(APP, |s| {
        blank(s, 600, 400)?;
        // 1. Emoji tool: the summary starts as "Browse emojis"
        select_tool(&mut s.client, "Emoji")?;
        click_image(&mut s.client, (100.0, 100.0))?;
        wait_text(&mut s.client, "Browse emojis")?;
        // 2. A search shows its match count
        fill(&mut s.client, "editor", "emoji-search", "smile")?;
        let found = wait_text(&mut s.client, "Search results")?;
        check(found.contains(" matches"), || format!("summary {found:?}"))?;
        // 3. A group with an empty search shows "<group> • N emojis"
        fill(&mut s.client, "editor", "emoji-search", "")?;
        let mut rows = Vec::new();
        // The first click after a layout change can be swallowed: click again while no row shows
        for _ in 0..4 {
            click_ed(&mut s.client, "emoji-group")?;
            // The rows are drawn a frame or two after the click
            for _ in 0..8 {
                nudge(&mut s.client);
                std::thread::sleep(Duration::from_millis(150));
                rows = nodes_with(&mut s.client, "editor", "emoji-group-opt-");
                // Enough rows are there
                if rows.len() > 1 {
                    break;
                }
            }
            // The list is open
            if rows.len() > 1 {
                break;
            }
        }
        let second = rows
            .get(1)
            .and_then(|r| r["id"].as_str())
            .ok_or_else(|| {
                format!(
                    "no second group: {:?}",
                    ids(&mut s.client)
                        .into_iter()
                        .filter(|i| i.contains("emoji"))
                        .collect::<Vec<_>>()
                )
            })?
            .to_owned();
        click_ed(&mut s.client, &second)?;
        wait_text(&mut s.client, " emojis")?;
        click_ed(&mut s.client, "emoji-cancel")?;
        wait_no_id(&mut s.client, "emoji-cancel")?;
        // 4. Insert image dialog: the X closes it without inserting
        let incoming = s.personal_folder.join("cov-e").join("incoming.png");
        write_png(&incoming, 100, 50, [128, 128, 128, 255])?;
        answer_dialog(&mut s.client, "open", Some(&incoming))?;
        select_tool(&mut s.client, "Image")?;
        click_image(&mut s.client, (50.0, 50.0))?;
        wait_id(&mut s.client, "s-ed-05")?;
        click_ed(&mut s.client, "insert-close")?;
        wait_no_id(&mut s.client, "s-ed-05")?;
        let state = probe(&mut s.client)?;
        check(
            sx_e2e_client::editor::annotations(&state).is_empty()
                && (num(&state, "width"), num(&state, "height")) == (600.0, 400.0),
            || format!("the insert changed the picture: {state}"),
        )
    });
}

/// Covers: [F-ED-02][S-ED-02] with no recent files the hint shows; the X closes the editor
#[test]
fn with_no_recent_files_the_hint_shows_the_x_closes_the_editor() {
    run(APP, |s| {
        sx_e2e_client::editor::open_start(&mut s.client)?;
        // 1. A fresh profile has opened nothing yet: the hint shows and no recent entry does
        wait_text(&mut s.client, "No recent image files yet.")?;
        check(
            !ids(&mut s.client).iter().any(|i| i == "editor-start-recent-0"),
            || "a recent entry is listed".into(),
        )?;
        // 2. The start screen's Exit button (the original's X) leaves the editor
        click_ed(&mut s.client, "editor-start-exit")?;
        sx_e2e_client::harness::wait_for(Duration::from_secs(10), "the editor closed", || {
            ids(&mut s.client)
                .iter()
                .all(|i| i != "editor-start")
                .then_some(())
        })
    });
}

/// Covers: [F-ED-16][S-ED-01] Browse… shows the chosen picture's path
#[test]
fn browse_shows_the_chosen_picture_s_path() {
    run(APP, |s| {
        blank(s, 300, 200)?;
        // 1. Background ▸ Image: no path yet
        click_ed(&mut s.client, "tb-Background")?;
        wait_id(&mut s.client, "bg-type")?;
        sx_e2e_client::editor::pick_background_type(&mut s.client, "Image")?;
        let state = probe(&mut s.client)?;
        check(state["background"]["imagePath"] == "", || {
            format!("the path starts empty: {state}")
        })?;
        // 2. Browse… with a scripted open dialog shows the chosen picture's path
        let folder = s.personal_folder.join("cov-e");
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let path = folder.join("background.png");
        write_png(&path, 64, 64, [128, 128, 128, 255])?;
        answer_dialog(&mut s.client, "open", Some(&path))?;
        click_ed(&mut s.client, "bg-browse")?;
        wait_probe(&mut s.client, "the chosen path", |p| {
            p["background"]["imagePath"] == path.to_string_lossy().as_ref()
        })
        .map(|_| ())
    });
}

/// Covers: [F-ED-16][S-ED-01] the colour picker offers Pick color from screen
#[test]
#[ignore = "owner: unbuilt parity gap (plan D18): the Rust Background colour is a hex field with no picker popup and no screen eyedropper; needs a card"]
fn the_colour_picker_offers_pick_color_from_screen() {
    panic!("the Background colour has no eyedropper yet");
}

/// Covers: [F-ED-30][S-ED-08] Move down puts a tool below its successor; the last row's button is disabled
#[test]
fn move_down_puts_a_tool_below_its_successor_the_last_row_s_button_is_disabled() {
    // The toolbar dialog rows in drawn order: the tool ids of the `tbc-down-*` buttons sorted by their top edge
    fn order(s: &mut Session) -> Vec<(String, bool)> {
        let mut rows: Vec<(f64, String, bool)> = nodes_with(&mut s.client, "editor", "tbc-down-")
            .into_iter()
            .map(|n| {
                (
                    n["bounds"][1].as_f64().unwrap_or(0.0),
                    n["id"]
                        .as_str()
                        .unwrap_or_default()
                        .trim_start_matches("tbc-down-")
                        .to_owned(),
                    n["enabled"] == true,
                )
            })
            .collect();
        rows.sort_by(|a, b| a.0.total_cmp(&b.0));
        rows.into_iter().map(|(_, id, enabled)| (id, enabled)).collect()
    }
    run(APP, |s| {
        blank(s, 300, 200)?;
        // 1. The customisation dialog (opened by the probe: the task settings entry point is not built)
        s.client.call("editor.core", json!({ "op": "customize" }))?;
        wait_id(&mut s.client, "s-ed-08")?;
        wait_id(&mut s.client, "tbc-save")?;
        let initial = order(s);
        check(initial.len() > 2, || {
            format!("the dialog lists the tools: {initial:?}")
        })?;
        let (first, second) = (initial[0].0.clone(), initial[1].0.clone());
        // 2. Move down on the first row swaps it with the second
        click_ed(&mut s.client, &format!("tbc-down-{first}"))?;
        sx_e2e_client::harness::wait_for(Duration::from_secs(10), "the swap", || {
            let now = order(s);
            (now.len() > 1 && now[0].0 == second && now[1].0 == first).then_some(())
        })?;
        // 3. The last row cannot move down
        let last = order(s).pop().ok_or("no rows")?;
        check(!last.1, || {
            format!("the last row's Move down is enabled: {}", last.0)
        })?;
        // 4. Cancel leaves the saved toolbar alone
        click_ed(&mut s.client, "tbc-cancel")?;
        wait_no_id(&mut s.client, "s-ed-08")?;
        let state = probe(&mut s.client)?;
        check(
            state["toolbar"].to_string().find(&first) < state["toolbar"].to_string().find(&second),
            || format!("the saved toolbar kept its order: {}", state["toolbar"]),
        )
    });
}
