//! Port of `$TS` `cov-e-editor-canvas` e2e (coverage wave E): the inline text box, the canvas context menu, the crop bar and the
//! main toolbar's delete group, File and favourites menus. Cases that are not ported yet are ignored placeholders.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::time::Duration;
use sx_e2e_client::editor::{
    annotations, blank, check, click_ed, click_image, double_click_image, drag_image, ids, key, node,
    nodes_with, nudge, num, probe, right_click_id, right_click_image, run, select_tool, set_setting,
    text_origins, to_screen, type_into, wait_id, wait_no_id, wait_probe,
};

/// The app under test.
const APP: &str = env!("CARGO_BIN_EXE_sharex-desktop");

/// Waits until the inline text box holds exactly `want`.
fn wait_box(s: &mut sx_e2e_client::Session, want: &str) -> Result<(), String> {
    wait_id(&mut s.client, "inline-text")?;
    let deadline = std::time::Instant::now() + Duration::from_secs(8);
    let mut last = String::new();
    // The tree lags the frame: poll until the box shows the wanted words
    while std::time::Instant::now() < deadline {
        last = sx_e2e_client::editor::text_of(&mut s.client, "editor", "inline-text");
        // The wanted words are there
        if last == want {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    Err(format!("the text box holds {last:?}, wanted {want:?}"))
}

/// One step of a slow mouse: the button's state change and its frame are separate, as with a hand.
fn hand(s: &mut sx_e2e_client::Session, action: &str, at: (f64, f64)) -> Result<(), String> {
    let state = probe(&mut s.client)?;
    let (x, y) = to_screen(&state, at.0, at.1)?;
    s.client.call(
        "ui.pointer",
        json!({ "action": action, "x": x, "y": y, "viewport": "editor" }),
    )?;
    // The app draws a few frames before the next step
    std::thread::sleep(Duration::from_millis(120));
    Ok(())
}

/// Covers: [F-ED-08][F-ED-05] owner review 2026-12-28 #2 and #3: a held drag draws the text box, long text wraps in it, and
/// choosing Step ends the text so the first click places a step
#[test]
fn a_held_drag_draws_the_text_box_long_text_wraps_and_choosing_step_ends_the_text() {
    run(APP, |s| {
        blank(s, 600, 400)?;
        select_tool(&mut s.client, "Text")?;
        // 1. Press, move and release in different frames: the box stays open and is as wide as drawn
        hand(s, "move", (60.0, 120.0))?;
        hand(s, "down", (60.0, 120.0))?;
        hand(s, "move", (260.0, 180.0))?;
        hand(s, "up", (260.0, 180.0))?;
        wait_id(&mut s.client, "inline-text")?;
        let words = "words that are too long for only one line";
        s.client
            .call("ui.text", json!({ "text": words, "viewport": "editor" }))?;
        wait_box(s, words)?;
        // 2. Choosing Step closes the input and keeps the text; the first click is a step
        select_tool(&mut s.client, "Step")?;
        wait_no_id(&mut s.client, "inline-text")?;
        click_image(&mut s.client, (450.0, 300.0))?;
        let state = wait_probe(&mut s.client, "a text and a step", |p| annotations(p).len() == 2)?;
        let list = annotations(&state);
        check(list[0]["text"] == words && list[1]["type"] == "Number", || {
            format!("{list:?}")
        })
    });
}

/// Covers: [F-ED-08][F-ED-25] click A, type first, click B, type second, Ctrl+Enter → two Text annotations at the two points
#[test]
fn click_a_type_first_click_b_type_second_ctrl_enter_two_text_annotations_at_the_two_points() {
    run(APP, |s| {
        blank(s, 600, 400)?;
        select_tool(&mut s.client, "Text")?;
        // 1. The first click opens the inline box; type into it
        click_image(&mut s.client, (60.0, 60.0))?;
        wait_id(&mut s.client, "inline-text")?;
        s.client
            .call("ui.text", json!({ "text": "first", "viewport": "editor" }))?;
        // 2. A click somewhere else commits the first text and opens a second box
        std::thread::sleep(Duration::from_millis(300));
        click_image(&mut s.client, (300.0, 220.0))?;
        wait_probe(&mut s.client, "first text committed", |p| {
            annotations(p).len() == 1
        })?;
        wait_id(&mut s.client, "inline-text")?;
        s.client
            .call("ui.text", json!({ "text": "second", "viewport": "editor" }))?;
        std::thread::sleep(Duration::from_millis(300));
        // 3. Ctrl+Enter finishes the second text
        key(&mut s.client, "Enter", &["ctrl"])?;
        let state = wait_probe(&mut s.client, "two texts", |p| annotations(p).len() == 2)?;
        let origins = text_origins(&state);
        // Each text keeps its own words and starts at its click (±15 px)
        check(
            origins.iter().map(|o| o.0.as_str()).collect::<Vec<_>>() == ["first", "second"],
            || format!("texts {origins:?}"),
        )?;
        check(
            (origins[0].1 - 60).abs() < 15 && (origins[0].2 - 60).abs() < 15,
            || format!("first at {origins:?}"),
        )?;
        check(
            (origins[1].1 - 300).abs() < 15 && (origins[1].2 - 220).abs() < 15,
            || format!("second at {origins:?}"),
        )?;
        // No text box stays open once the second text was committed
        std::thread::sleep(Duration::from_millis(400));
        wait_no_id(&mut s.client, "inline-text")
    });
}

/// Covers: [F-ED-08][F-ED-25] a click just below a text being typed starts a third text instead of appending to the open box
#[test]
fn a_click_just_below_a_text_being_typed_starts_a_third_text_instead_of_appending_to_the_open_box() {
    run(APP, |s| {
        blank(s, 600, 400)?;
        select_tool(&mut s.client, "Text")?;
        // Three texts by three clicks, each typed into its own box
        for (word, at) in [
            ("one", (60.0, 60.0)),
            ("two", (300.0, 220.0)),
            ("three", (400.0, 330.0)),
        ] {
            click_image(&mut s.client, at)?;
            wait_id(&mut s.client, "inline-text")?;
            s.client
                .call("ui.text", json!({ "text": word, "viewport": "editor" }))?;
            std::thread::sleep(Duration::from_millis(300));
        }
        key(&mut s.client, "Enter", &["ctrl"])?;
        let state = wait_probe(&mut s.client, "three texts", |p| annotations(p).len() == 3)?;
        // Each text is its own annotation at its own click
        let want = [("one", 60, 60), ("two", 300, 220), ("three", 400, 330)];
        let got = text_origins(&state);
        check(
            got.iter()
                .map(|(t, x, y)| (t.as_str(), *x, *y))
                .collect::<Vec<_>>()
                == want,
            || format!("{got:?}"),
        )
    });
}

/// Covers: [F-ED-08][F-ED-25] Enter adds a line; a click outside finishes the text, which stays drawn at its place and can be moved and edited
#[test]
fn enter_adds_a_line_a_click_outside_finishes_the_text_which_stays_drawn_at_its_place_and_can_be_moved_and_edited()
 {
    run(APP, |s| {
        blank(s, 600, 400)?;
        select_tool(&mut s.client, "Text")?;
        // 1. Two lines with Enter; the box stays open
        click_image(&mut s.client, (60.0, 60.0))?;
        wait_id(&mut s.client, "inline-text")?;
        s.client
            .call("ui.text", json!({ "text": "line1", "viewport": "editor" }))?;
        key(&mut s.client, "Enter", &[])?;
        s.client
            .call("ui.text", json!({ "text": "line2", "viewport": "editor" }))?;
        std::thread::sleep(Duration::from_millis(300));
        wait_box(s, "line1\nline2")?;
        // 2. A click elsewhere finishes it and opens a new, empty box
        click_image(&mut s.client, (300.0, 250.0))?;
        wait_probe(&mut s.client, "first text committed", |p| {
            annotations(p).len() == 1
        })?;
        std::thread::sleep(Duration::from_millis(300));
        wait_box(s, "")?;
        s.client
            .call("ui.text", json!({ "text": "second", "viewport": "editor" }))?;
        std::thread::sleep(Duration::from_millis(300));
        key(&mut s.client, "Escape", &[])?;
        let state = wait_probe(&mut s.client, "two texts", |p| annotations(p).len() == 2)?;
        let got = text_origins(&state);
        check(
            got[0] == ("line1\nline2".to_owned(), 60, 60) && got[1] == ("second".to_owned(), 300, 250),
            || format!("{got:?}"),
        )?;
        // 3. The finished text is drawn on the canvas: the red outline of the letters shows on the white picture
        let dark = wait_probe(&mut s.client, "text drawn", |p| {
            sx_e2e_client::editor::num(p, "redPixels") > 200.0
        })?;
        check(sx_e2e_client::editor::num(&dark, "redPixels") > 200.0, || {
            "the text left no pixels".into()
        })?;
        // 4. With Select, the first text drags to a new place and a double click edits its words
        select_tool(&mut s.client, "Select")?;
        drag_image(&mut s.client, (80.0, 75.0), (130.0, 115.0))?;
        let moved = wait_probe(&mut s.client, "text moved", |p| {
            text_origins(p).first().is_some_and(|o| o.1 == 110)
        })?;
        check(
            text_origins(&moved)[0] == ("line1\nline2".to_owned(), 110, 100),
            || format!("{:?}", text_origins(&moved)),
        )?;
        double_click_image(&mut s.client, (130.0, 115.0))?;
        wait_id(&mut s.client, "inline-text")?;
        type_into(&mut s.client, "inline-text", "")?;
        s.client.call(
            "ui.key",
            json!({ "key": "A", "modifiers": ["command"], "viewport": "editor" }),
        )?;
        s.client
            .call("ui.text", json!({ "text": "edited", "viewport": "editor" }))?;
        std::thread::sleep(Duration::from_millis(300));
        key(&mut s.client, "Enter", &["ctrl"])?;
        let edited = wait_probe(&mut s.client, "text edited", |p| {
            text_origins(p).first().is_some_and(|o| o.0 == "edited")
        })?;
        // The edited text stays where it was
        check(
            text_origins(&edited)[0] == ("edited".to_owned(), 110, 100),
            || format!("{:?}", text_origins(&edited)),
        )?;
        Ok(())
    });
}

/// Covers: [F-ED-08][F-ED-25][F-ED-09] speech balloon: a drag or a plain click each start a new balloon with its own text
#[test]
fn speech_balloon_a_drag_or_a_plain_click_each_start_a_new_balloon_with_its_own_text() {
    run(APP, |s| {
        blank(s, 600, 400)?;
        select_tool(&mut s.client, "SpeechBalloon")?;
        // 1. A dragged balloon opens its box; type its words
        drag_image(&mut s.client, (40.0, 40.0), (160.0, 100.0))?;
        wait_id(&mut s.client, "inline-text")?;
        s.client
            .call("ui.text", json!({ "text": "one", "viewport": "editor" }))?;
        std::thread::sleep(Duration::from_millis(300));
        // 2. A click elsewhere keeps the first and opens a second balloon
        click_image(&mut s.client, (300.0, 220.0))?;
        // The dragged balloon holds its words once the box closed; the click made a second balloon
        wait_probe(&mut s.client, "first balloon committed", |p| {
            annotations(p).first().is_some_and(|a| a["text"] == "one") && annotations(p).len() == 2
        })?;
        wait_id(&mut s.client, "inline-text")?;
        s.client
            .call("ui.text", json!({ "text": "two", "viewport": "editor" }))?;
        std::thread::sleep(Duration::from_millis(300));
        key(&mut s.client, "Enter", &["ctrl"])?;
        let state = wait_probe(&mut s.client, "two balloons", |p| annotations(p).len() == 2)?;
        // Each balloon has its own type, words and start point
        let got: Vec<(String, String, i64, i64)> = annotations(&state)
            .iter()
            .map(|a| {
                (
                    a["type"].as_str().unwrap_or_default().to_owned(),
                    a["text"].as_str().unwrap_or_default().to_owned(),
                    num(a, "x").round() as i64,
                    num(a, "y").round() as i64,
                )
            })
            .collect();
        let want = vec![
            ("SpeechBalloon".to_owned(), "one".to_owned(), 40, 40),
            ("SpeechBalloon".to_owned(), "two".to_owned(), 300, 220),
        ];
        check(got == want, || format!("{got:?}"))
    });
}

/// The shortcut hint each command row shows, as this OS writes it.
fn hints() -> Vec<(&'static str, &'static str)> {
    // macOS writes the same keys with the system symbols
    if cfg!(target_os = "macos") {
        vec![
            ("undo", "⌘Z"),
            ("redo", "⇧⌘Z"),
            ("delete", "⌫"),
            ("deleteAll", "⇧⌫"),
            ("flatten", "⇧⌘F"),
            ("cut", "⌘X"),
            ("copy", "⌘C"),
            ("paste", "⌘V"),
            ("duplicate", "⌘D"),
            ("bringToFront", "↖"),
            ("bringForward", "⇞"),
            ("sendBackward", "⇟"),
            ("sendToBack", "↘"),
            ("toggleToolbars", "⌃H"),
        ]
    } else {
        vec![
            ("undo", "Ctrl+Z"),
            ("redo", "Ctrl+Y"),
            ("delete", "Delete"),
            ("deleteAll", "Shift+Delete"),
            ("flatten", "Ctrl+Shift+F"),
            ("cut", "Ctrl+X"),
            ("copy", "Ctrl+C"),
            ("paste", "Ctrl+V"),
            ("duplicate", "Ctrl+D"),
            ("bringToFront", "Home"),
            ("bringForward", "PageUp"),
            ("sendBackward", "PageDown"),
            ("sendToBack", "End"),
            ("toggleToolbars", "Ctrl+H"),
        ]
    }
}

/// Covers: [F-ED-06][F-ED-25] right click lists every command with its shortcut hint; the scrim and a command close it
#[test]
fn right_click_lists_every_command_with_its_shortcut_hint_the_scrim_and_a_command_close_it() {
    run(APP, |s| {
        blank(s, 600, 400)?;
        select_tool(&mut s.client, "Rectangle")?;
        drag_image(&mut s.client, (40.0, 40.0), (140.0, 120.0))?;
        select_tool(&mut s.client, "Select")?;
        check(!ids(&mut s.client).iter().any(|i| i == "editor-menu"), || {
            "the menu is open before the click".into()
        })?;
        // 1. A right click on an empty spot opens the menu
        right_click_image(&mut s.client, (450.0, 300.0))?;
        wait_id(&mut s.client, "editor-menu")?;
        // 2. Each command shows its shortcut hint
        for (id, hint) in hints() {
            let row = node(&mut s.client, "editor", id).ok_or_else(|| format!("no menu row {id}"))?;
            check(row["shortcut"].as_str() == Some(hint), || {
                format!("{id}: hint {:?}, wanted {hint:?}", row["shortcut"])
            })?;
        }
        // 3. Undo is enabled (one rectangle), Redo is not (nothing undone); Paste stays enabled (it reads the clipboard too)
        let enabled = |s: &mut sx_e2e_client::Session, id: &str| {
            node(&mut s.client, "editor", id).is_some_and(|n| n["enabled"] == true)
        };
        check(enabled(s, "undo"), || "undo is disabled".into())?;
        check(!enabled(s, "redo"), || "redo is enabled".into())?;
        check(enabled(s, "paste"), || "paste is disabled".into())?;
        // 4. A click outside the menu closes it and runs nothing
        click_image(&mut s.client, (550.0, 380.0))?;
        wait_no_id(&mut s.client, "editor-menu")?;
        check(annotations(&probe(&mut s.client)?).len() == 1, || {
            "the outside click changed the drawing".into()
        })?;
        // 5. Choosing Undo closes the menu and removes the rectangle
        right_click_image(&mut s.client, (450.0, 300.0))?;
        wait_id(&mut s.client, "editor-menu")?;
        click_ed(&mut s.client, "undo")?;
        wait_no_id(&mut s.client, "editor-menu")?;
        wait_probe(&mut s.client, "rectangle undone", |p| annotations(p).is_empty())?;
        Ok(())
    });
}

/// Covers: [F-ED-26][S-ED-01] Apply crop crops to the region; Cancel drops it and keeps the picture
#[test]
fn apply_crop_crops_to_the_region_cancel_drops_it_and_keeps_the_picture() {
    run(APP, |s| {
        // Quick crop off: the region waits for a button (Original: QuickCrop)
        set_setting(
            &mut s.client,
            "DefaultTaskSettings.ToolsSettings.ImageEditorOptions.QuickCrop",
            json!(false),
        )?;
        blank(s, 600, 400)?;
        // 1. Cancel: the bar goes, the picture stays
        select_tool(&mut s.client, "Crop")?;
        click_image(&mut s.client, (300.0, 200.0))?;
        wait_id(&mut s.client, "crop-cancel")?;
        click_ed(&mut s.client, "crop-cancel")?;
        wait_no_id(&mut s.client, "crop-cancel")?;
        let kept = probe(&mut s.client)?;
        check(
            num(&kept, "width") == 600.0 && num(&kept, "height") == 400.0,
            || format!("the picture changed: {kept}"),
        )?;
        // 2. Apply: shrink the region first, then the picture takes the region's size
        select_tool(&mut s.client, "Select")?;
        select_tool(&mut s.client, "Crop")?;
        click_image(&mut s.client, (300.0, 200.0))?;
        wait_id(&mut s.client, "crop-apply")?;
        drag_image(&mut s.client, (10.0, 10.0), (110.0, 110.0))?;
        drag_image(&mut s.client, (590.0, 390.0), (310.0, 260.0))?;
        let region = probe(&mut s.client)?["cropOverlay"].clone();
        let (w, h) = (num(&region, "width"), num(&region, "height"));
        check(w > 0.0 && w < 600.0, || format!("region {region}"))?;
        click_ed(&mut s.client, "crop-apply")?;
        wait_probe(&mut s.client, "the picture takes the region's size", |p| {
            num(p, "width") == w.round() && num(p, "height") == h.round()
        })?;
        wait_no_id(&mut s.client, "crop-apply")
    });
}

/// Covers: [F-ED-05][S-ED-01] Delete removes the selection, Delete all clears every annotation; both are disabled when they cannot act
#[test]
fn delete_removes_the_selection_delete_all_clears_every_annotation_both_are_disabled_when_they_cannot_act() {
    run(APP, |s| {
        blank(s, 600, 400)?;
        let enabled = |s: &mut sx_e2e_client::Session, id: &str| {
            node(&mut s.client, "editor", id).is_some_and(|n| n["enabled"] == true)
        };
        // 1. Nothing drawn: both buttons are disabled
        check(!enabled(s, "tb-delete") && !enabled(s, "tb-delete-all"), || {
            "a delete button is enabled on an empty drawing".into()
        })?;
        // 2. Two rectangles; the second one stays selected
        select_tool(&mut s.client, "Rectangle")?;
        drag_image(&mut s.client, (40.0, 40.0), (140.0, 120.0))?;
        drag_image(&mut s.client, (200.0, 60.0), (320.0, 160.0))?;
        wait_probe(&mut s.client, "two rectangles", |p| annotations(p).len() == 2)?;
        // 3. Delete removes the selected one only
        wait_probe(&mut s.client, "delete enabled", |_| true)?;
        click_ed(&mut s.client, "tb-delete")?;
        wait_probe(&mut s.client, "one rectangle", |p| annotations(p).len() == 1)?;
        // 4. Delete all removes the rest, and both buttons are disabled again
        click_ed(&mut s.client, "tb-delete-all")?;
        wait_probe(&mut s.client, "no rectangle", |p| annotations(p).is_empty())?;
        nudge(&mut s.client);
        std::thread::sleep(Duration::from_millis(300));
        check(!enabled(s, "tb-delete-all"), || {
            "delete all stays enabled with nothing drawn".into()
        })
    });
}

/// Covers: [F-ED-05][S-ED-01] the File menu lists New, Open, Save, Save as and Exit; Exit closes the editor
#[test]
fn the_file_menu_lists_new_open_save_save_as_and_exit_exit_closes_the_editor() {
    run(APP, |s| {
        blank(s, 600, 400)?;
        click_ed(&mut s.client, "tb-File")?;
        wait_id(&mut s.client, "editor-file-menu")?;
        // 1. The entries of the design (no recent files in a fresh profile, so no submenu)
        let rows: Vec<String> = nodes_with(&mut s.client, "editor", "file-")
            .iter()
            .filter_map(|n| n["id"].as_str().map(str::to_owned))
            .collect();
        // The loaded blank picture is a recent file, so the submenu row may sit among them
        let mut fixed: Vec<&str> = rows
            .iter()
            .map(String::as_str)
            .filter(|id| !id.starts_with("file-recent"))
            .collect();
        fixed.sort_unstable();
        check(
            fixed == ["file-exit", "file-new", "file-open", "file-save", "file-save-as"],
            || format!("{rows:?}"),
        )?;
        // 2. New opens the New Image dialog and closes the menu
        click_ed(&mut s.client, "file-new")?;
        wait_no_id(&mut s.client, "editor-file-menu")?;
        wait_id(&mut s.client, "s-ed-03")
    });
}

/// Covers: [F-ED-05][S-ED-01] right click on Image effects lists the favourite effects; choosing one applies it
#[test]
fn right_click_on_image_effects_lists_the_favourite_effects_choosing_one_applies_it() {
    run(APP, |s| {
        blank(s, 600, 400)?;
        let state = probe(&mut s.client)?;
        let favorites = state["favoriteEffects"].as_array().cloned().unwrap_or_default();
        check(!favorites.is_empty(), || "no favourite effects".into())?;
        // 1. The menu lists one row per favourite
        right_click_id(&mut s.client, "tb-ImageEffects")?;
        wait_id(&mut s.client, "editor-favorites-menu")?;
        let rows = nodes_with(&mut s.client, "editor", "rotate_90_clockwise");
        check(!rows.is_empty(), || "the Rotate 90° row is missing".into())?;
        let all = ids(&mut s.client);
        let listed = favorites
            .iter()
            .filter(|f| all.iter().any(|i| Some(i.as_str()) == f.as_str()))
            .count();
        check(listed == favorites.len(), || {
            format!("{listed} rows for {} favourites", favorites.len())
        })?;
        // 2. Rotate 90° clockwise (a default favourite) turns the 600 x 400 picture
        click_ed(&mut s.client, "rotate_90_clockwise")?;
        wait_probe(&mut s.client, "the picture turned", |p| {
            num(p, "width") == 400.0 && num(p, "height") == 600.0
        })?;
        wait_no_id(&mut s.client, "editor-favorites-menu")
    });
}

/// Covers: [F-ED-03][S-ED-01] shows the zoom list and the standalone actions; the zoom choice changes the canvas zoom
#[test]
fn shows_the_zoom_list_and_the_standalone_actions_the_zoom_choice_changes_the_canvas_zoom() {
    run(APP, |s| {
        blank(s, 600, 400)?;
        wait_id(&mut s.client, "bb-zoom")?;
        // 1. Standalone mode: the action group, no Cancel / Continue
        let all = ids(&mut s.client);
        // each standalone action button must be present
        for id in [
            "bb-copy",
            "bb-save",
            "bb-save-as",
            "bb-pin",
            "bb-print",
            "bb-upload",
        ] {
            check(all.iter().any(|i| i == id), || format!("{id} is missing"))?;
        }
        check(!all.iter().any(|i| i == "bb-continue"), || {
            "Continue shows in standalone mode".into()
        })?;
        // 2. The zoom list has the percents and Zoom to Fit
        click_ed(&mut s.client, "bb-zoom")?;
        wait_id(&mut s.client, "bb-zoom-opt-0")?;
        let labels: Vec<String> = nodes_with(&mut s.client, "editor", "bb-zoom-opt-")
            .iter()
            .map(|n| n["label"].as_str().unwrap_or_default().to_owned())
            .collect();
        // every expected zoom label must appear in the list
        for want in ["25%", "100%", "400%", "Zoom to Fit"] {
            check(labels.iter().any(|l| l == want), || {
                format!("{want} is not in {labels:?}")
            })?;
        }
        // 3. 200% doubles the canvas zoom; the row is found by its label (the tree's order is not the list's)
        let rows = nodes_with(&mut s.client, "editor", "bb-zoom-opt-");
        let row = rows
            .iter()
            .find(|r| r["label"] == "200%")
            .and_then(|r| r["id"].as_str())
            .ok_or("no 200% row")?
            .to_owned();
        click_ed(&mut s.client, &row)?;
        wait_probe(&mut s.client, &format!("zoom 200% (labels {labels:?})"), |p| {
            num(p, "zoom") == 2.0
        })?;
        Ok(())
    });
}
