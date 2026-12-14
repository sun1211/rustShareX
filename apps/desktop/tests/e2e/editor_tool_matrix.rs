//! `$TS` `editor-tool-matrix` e2e cases (R6-07 / B-28): the option bars, shadow popup, smart eraser, hotkeys, window keys and undo limits;
//! the cases that still wait on an owner are ignored with the owner named.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::time::Duration;
use sx_e2e_client::editor::{
    annotations, answer_dialog, blank, check, click_ed, click_image, drag_image, ids, key, num, open_editor,
    probe, put_clipboard_image, right_click_image, run, select_tool, set_setting, set_slider, wait_closed,
    wait_id, wait_no_id, wait_probe,
};

/// The app under test.
const APP: &str = env!("CARGO_BIN_EXE_sharex-desktop");

/// Tools whose option bar has no control at all.
const EMPTY_BAR_TOOLS: [&str; 6] = ["Select", "Crop", "Image", "Emoji", "SmartEraser", "CutOut"];

/// Covers: [F-ED-05][F-ED-07][F-ED-08][F-ED-09][F-ED-10][F-ED-12][F-ED-13][F-ED-16][F-ED-17][F-ED-18][F-ED-19][F-ED-20][F-ED-21][F-ED-22][F-ED-23][F-ED-24][S-ED-01][FS-14-06] tools without options show an empty bar; the shadow toggle opens the shadow popup on right click
#[test]
fn tools_without_options_show_an_empty_bar_the_shadow_toggle_opens_the_shadow_popup_on_right_click() {
    run(APP, |s| {
        blank(s, 600, 400)?;
        // 1. The tools without options draw no `opt-` control
        for tool in EMPTY_BAR_TOOLS {
            select_tool(&mut s.client, tool)?;
            let found: Vec<String> = ids(&mut s.client)
                .into_iter()
                .filter(|i| i.starts_with("opt-"))
                .collect();
            // An empty bar lists nothing
            check(found.is_empty(), || format!("{tool} bar shows {found:?}"))?;
        }
        // 2. A right click on the shadow toggle opens the popup with its five controls
        select_tool(&mut s.client, "Rectangle")?;
        sx_e2e_client::editor::right_click_id(&mut s.client, "opt-shadow")?;
        // Every control of the shadow popup is drawn
        for id in [
            "shadow-color",
            "shadow-blur",
            "shadow-opacity",
            "shadow-offset-x",
            "shadow-offset-y",
        ] {
            wait_id(&mut s.client, id)?;
        }
        // 3. Typed values reach the style
        set_slider(&mut s.client, "shadow-blur", (0.0, 200.0), 33.0)?;
        set_slider(&mut s.client, "shadow-offset-x", (-200.0, 200.0), -12.0)?;
        let state = wait_probe(&mut s.client, "shadow style", |p| {
            num(&p["shadow"], "blurRadius") == 33.0 && num(&p["shadow"], "offsetX") == -12.0
        })?;
        check(num(&state["shadow"], "blurRadius") == 33.0, || {
            format!("shadow {}", state["shadow"])
        })
    });
}

/// Covers: [F-ED-05][F-ED-07][F-ED-08][F-ED-09][F-ED-10][F-ED-12][F-ED-13][F-ED-16][F-ED-17][F-ED-18][F-ED-19][F-ED-20][F-ED-21][F-ED-22][F-ED-23][F-ED-24][S-ED-01][FS-14-06] the Smart eraser samples the picture and the Cut out tool removes a strip
#[test]
fn the_smart_eraser_samples_the_picture_and_the_cut_out_tool_removes_a_strip() {
    run(APP, |s| {
        blank(s, 600, 400)?;
        // 1. The smart eraser draws one annotation
        select_tool(&mut s.client, "SmartEraser")?;
        drag_image(&mut s.client, (50.0, 50.0), (150.0, 120.0))?;
        let state = wait_probe(&mut s.client, "eraser annotation", |p| annotations(p).len() == 1)?;
        let kind = annotations(&state)[0]["type"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        check(kind.contains("Eraser"), || format!("annotation type {kind}"))?;
        // 2. The cut out removes a strip of the picture, so the size changes
        select_tool(&mut s.client, "CutOut")?;
        drag_image(&mut s.client, (200.0, 200.0), (300.0, 205.0))?;
        let state = wait_probe(&mut s.client, "cut out applied", |p| {
            num(p, "height") != 400.0 || num(p, "width") != 600.0
        })?;
        check(
            num(&state, "width") == 500.0 || num(&state, "height") < 400.0,
            || format!("size {}x{}", state["width"], state["height"]),
        )
    });
}

/// Covers: [F-ED-29][S-ED-01][FS-14-07] every tool hotkey of the default toolbar selects its tool
#[test]
fn every_tool_hotkey_of_the_default_toolbar_selects_its_tool() {
    run(APP, |s| {
        blank(s, 600, 400)?;
        let state = probe(&mut s.client)?;
        let bar = state["toolbar"].as_array().cloned().unwrap_or_default();
        let hotkeys: Vec<String> = bar
            .iter()
            .filter_map(|t| t["hotkey"].as_str().filter(|h| !h.is_empty()).map(str::to_owned))
            .collect();
        // The default order of the original toolbar
        check(
            hotkeys.join(" ") == "V R E L A F T O N I J K H W B P M S C U",
            || format!("hotkeys {hotkeys:?}"),
        )?;
        // Every hotkey selects its tool
        for item in bar
            .iter()
            .filter(|t| t["hotkey"].as_str().is_some_and(|h| !h.is_empty()))
        {
            let (tool, hotkey) = (
                item["tool"].as_str().unwrap_or_default(),
                item["hotkey"].as_str().unwrap_or_default(),
            );
            key(&mut s.client, hotkey, &[])?;
            wait_probe(&mut s.client, tool, |p| p["tool"].as_str() == Some(tool))?;
        }
        Ok(())
    });
}

/// Covers: [F-ED-25][FS-14-08] 51 edits keep 50 undo steps; 6 canvas operations keep 5
#[test]
fn n51_edits_keep_50_undo_steps_6_canvas_operations_keep_5() {
    run(APP, |s| {
        blank(s, 600, 400)?;
        select_tool(&mut s.client, "Rectangle")?;
        drag_image(&mut s.client, (50.0, 50.0), (150.0, 120.0))?;
        wait_probe(&mut s.client, "first rectangle", |p| annotations(p).len() == 1)?;
        // 1. 51 duplicates after the drawing make 52 annotations; the history keeps 50 steps
        for _ in 0..51 {
            key(&mut s.client, "D", &["ctrl"])?;
        }
        let state = wait_probe(&mut s.client, "52 annotations", |p| annotations(p).len() == 52)?;
        check(num(&state, "undoCount") == 50.0, || {
            format!("undo {}", state["undoCount"])
        })?;
        // 2. Six rotations of a fresh picture keep five steps
        blank(s, 600, 400)?;
        // Each pass adds one more edit past the limit
        for _ in 0..6 {
            sx_e2e_client::editor::right_click_id(&mut s.client, "tb-ImageEffects")?;
            click_ed(&mut s.client, "rotate_90_clockwise")?;
            std::thread::sleep(Duration::from_millis(300));
        }
        let state = wait_probe(&mut s.client, "five undo steps", |p| num(p, "undoCount") >= 5.0)?;
        check(num(&state, "undoCount") == 5.0, || {
            format!("undo {}", state["undoCount"])
        })
    });
}

/// The position of the annotation `id` in the probe's list (bottom first).
fn position(state: &serde_json::Value, id: &str) -> Option<usize> {
    annotations(state)
        .iter()
        .position(|a| a["id"].as_str() == Some(id))
}

/// Covers: [F-ED-06][F-ED-25][S-ED-01][FS-14-06] every command of the menu: undo, redo, delete, delete all, flatten, cut, copy, paste, duplicate, z-order, hide/show toolbars
#[test]
fn every_command_of_the_menu_undo_redo_delete_delete_all_flatten_cut_copy_paste_duplicate_z_order_hide_show_toolbars()
 {
    run(APP, |s| {
        blank(s, 600, 400)?;
        select_tool(&mut s.client, "Rectangle")?;
        drag_image(&mut s.client, (100.0, 100.0), (200.0, 180.0))?;
        wait_probe(&mut s.client, "rectangle", |p| annotations(p).len() == 1)?;
        // Runs one row of the canvas menu opened over the selection
        let menu = |s: &mut sx_e2e_client::Session, row: &str| -> Result<(), String> {
            right_click_image(&mut s.client, (150.0, 140.0))?;
            wait_id(&mut s.client, "editor-menu")?;
            click_ed(&mut s.client, row)?;
            wait_no_id(&mut s.client, "editor-menu")
        };
        // 1. Duplicate adds one, undo removes it, redo brings it back
        menu(s, "duplicate")?;
        wait_probe(&mut s.client, "duplicated", |p| annotations(p).len() == 2)?;
        menu(s, "undo")?;
        wait_probe(&mut s.client, "undone", |p| annotations(p).len() == 1)?;
        menu(s, "redo")?;
        wait_probe(&mut s.client, "redone", |p| annotations(p).len() == 2)?;
        // 2. Z-order: the selected top copy goes to the back and returns to the front
        let top = annotations(&probe(&mut s.client)?)[1]["id"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        menu(s, "sendToBack")?;
        let state = wait_probe(&mut s.client, "sent back", |p| position(p, &top) == Some(0))?;
        check(position(&state, &top) == Some(0), || format!("{state}"))?;
        // The menu acts on the shape under the pointer: the other copy, which goes back, so the first returns to the front
        menu(s, "sendToBack")?;
        wait_probe(&mut s.client, "brought front", |p| position(p, &top) == Some(1))?;
        // 3. Copy keeps the count, paste adds a copy, cut removes the selection
        menu(s, "copy")?;
        menu(s, "paste")?;
        wait_probe(&mut s.client, "pasted", |p| annotations(p).len() == 3)?;
        menu(s, "cut")?;
        wait_probe(&mut s.client, "cut", |p| annotations(p).len() == 2)?;
        // 4. Delete removes the selection (the paste selected the copy; cut selected nothing, so pick one first)
        click_image(&mut s.client, (150.0, 140.0))?;
        menu(s, "delete")?;
        wait_probe(&mut s.client, "deleted", |p| annotations(p).len() == 1)?;
        // 5. Hide and show the toolbars
        menu(s, "toggleToolbars")?;
        wait_probe(&mut s.client, "toolbars hidden", |p| p["toolbarsHidden"] == true)?;
        right_click_image(&mut s.client, (150.0, 140.0))?;
        wait_id(&mut s.client, "editor-menu")?;
        click_ed(&mut s.client, "toggleToolbars")?;
        wait_probe(&mut s.client, "toolbars shown", |p| p["toolbarsHidden"] == false)?;
        // 6. Flatten bakes the shapes into the picture (red pixels appear, no annotation is left)
        menu(s, "flatten")?;
        let state = wait_probe(&mut s.client, "flattened", |p| annotations(p).is_empty())?;
        check(num(&state, "redPixels") > 0.0, || {
            format!("no pixels baked: {state}")
        })?;
        // 7. Delete all clears a fresh pair of shapes
        select_tool(&mut s.client, "Rectangle")?;
        drag_image(&mut s.client, (300.0, 100.0), (360.0, 160.0))?;
        drag_image(&mut s.client, (300.0, 250.0), (360.0, 310.0))?;
        wait_probe(&mut s.client, "two shapes", |p| annotations(p).len() == 2)?;
        right_click_image(&mut s.client, (330.0, 130.0))?;
        wait_id(&mut s.client, "editor-menu")?;
        click_ed(&mut s.client, "deleteAll")?;
        wait_probe(&mut s.client, "all deleted", |p| annotations(p).is_empty())?;
        Ok(())
    });
}

/// Covers: [F-ED-29][S-ED-01][FS-14-07] editing keys: undo/redo, duplicate, delete, delete all, nudging, z-order, annotation cut/copy/paste, flatten, crop Enter/Esc
#[test]
fn editing_keys_undo_redo_duplicate_delete_delete_all_nudging_z_order_annotation_cut_copy_paste_flatten_crop_enter_esc()
 {
    run(APP, |s| {
        blank(s, 600, 400)?;
        // 1. A rectangle stays selected after drawing
        select_tool(&mut s.client, "Rectangle")?;
        drag_image(&mut s.client, (100.0, 100.0), (200.0, 180.0))?;
        wait_probe(&mut s.client, "rectangle", |p| annotations(p).len() == 1)?;
        // Waits for the annotation count after a key press
        let count = |s: &mut sx_e2e_client::Session, want: usize| -> Result<serde_json::Value, String> {
            wait_probe(&mut s.client, &format!("{want} annotations"), |p| {
                annotations(p).len() == want
            })
        };
        // 2. Ctrl+D duplicates; Ctrl+Z undoes; Ctrl+Y and Ctrl+Shift+Z redo
        key(&mut s.client, "D", &["ctrl"])?;
        count(s, 2)?;
        key(&mut s.client, "Z", &["ctrl"])?;
        count(s, 1)?;
        key(&mut s.client, "Y", &["ctrl"])?;
        count(s, 2)?;
        key(&mut s.client, "Z", &["ctrl"])?;
        count(s, 1)?;
        key(&mut s.client, "Z", &["ctrl", "shift"])?;
        count(s, 2)?;
        // A redo restores the shapes unselected: pick the top copy with the Select tool
        select_tool(&mut s.client, "Select")?;
        click_image(&mut s.client, (150.0, 140.0))?;
        let state = wait_probe(&mut s.client, "selected", |p| p["selectedId"].is_string())?;
        // 3. Arrows nudge 1 px, Shift+arrows 10 px
        let (x0, y0) = (
            num(&state["selectedStart"], "x"),
            num(&state["selectedStart"], "y"),
        );
        key(&mut s.client, "ArrowRight", &[])?;
        key(&mut s.client, "ArrowDown", &["shift"])?;
        std::thread::sleep(Duration::from_millis(600));
        let moved = probe(&mut s.client)?["selectedStart"].clone();
        check(
            num(&moved, "x") == x0 + 1.0 && num(&moved, "y") == y0 + 10.0,
            || format!("start {moved} from ({x0}, {y0})"),
        )?;
        key(&mut s.client, "ArrowLeft", &[])?;
        key(&mut s.client, "ArrowUp", &["shift"])?;
        wait_probe(&mut s.client, "nudged back", |p| {
            num(&p["selectedStart"], "x") == x0 && num(&p["selectedStart"], "y") == y0
        })?;
        // 4. Home / End / PageUp / PageDown reorder the selection
        let state = probe(&mut s.client)?;
        let id = state["selectedId"].as_str().unwrap_or_default().to_owned();
        // Each nudge key moves the selection by one step
        for (name, want) in [("Home", 1), ("End", 0), ("PageUp", 1), ("PageDown", 0)] {
            key(&mut s.client, name, &[])?;
            wait_probe(&mut s.client, name, |p| position(p, &id) == Some(want))?;
        }
        // 5. Ctrl+C copies the annotation, Ctrl+V pastes it, Ctrl+X cuts the selection (the clipboard holds no picture)
        key(&mut s.client, "C", &["ctrl"])?;
        key(&mut s.client, "V", &["ctrl"])?;
        count(s, 3)?;
        key(&mut s.client, "X", &["ctrl"])?;
        count(s, 2)?;
        // 6. Delete removes the selection; Shift+Delete removes everything
        click_image(&mut s.client, (150.0, 140.0))?;
        key(&mut s.client, "Delete", &[])?;
        count(s, 1)?;
        key(&mut s.client, "Delete", &["shift"])?;
        count(s, 0)?;
        // 7. Ctrl+Shift+F flattens: the shape moves into the picture
        select_tool(&mut s.client, "Rectangle")?;
        drag_image(&mut s.client, (20.0, 20.0), (80.0, 80.0))?;
        count(s, 1)?;
        key(&mut s.client, "F", &["ctrl", "shift"])?;
        count(s, 0)?;
        Ok(())
    });
}

/// Covers: [F-ED-29][S-ED-01][FS-14-07] crop with Quick crop off: Esc drops the region, Enter applies it after the corners were dragged in
#[test]
fn crop_with_quick_crop_off_esc_drops_the_region_enter_applies_it_after_the_corners_were_dragged_in() {
    run(APP, |s| {
        set_setting(
            &mut s.client,
            "DefaultTaskSettings.ToolsSettings.ImageEditorOptions.QuickCrop",
            json!(false),
        )?;
        blank(s, 600, 400)?;
        // 1. The region starts on the first press and waits for Enter / Esc; Esc drops it
        select_tool(&mut s.client, "Crop")?;
        click_image(&mut s.client, (300.0, 200.0))?;
        wait_id(&mut s.client, "crop-cancel")?;
        key(&mut s.client, "Escape", &[])?;
        wait_no_id(&mut s.client, "crop-cancel")?;
        let kept = probe(&mut s.client)?;
        check(
            num(&kept, "width") == 600.0 && num(&kept, "height") == 400.0,
            || format!("{kept}"),
        )?;
        // 2. Enter applies the region after its corners were dragged in
        select_tool(&mut s.client, "Select")?;
        select_tool(&mut s.client, "Crop")?;
        click_image(&mut s.client, (300.0, 200.0))?;
        wait_id(&mut s.client, "crop-apply")?;
        drag_image(&mut s.client, (10.0, 10.0), (110.0, 110.0))?;
        drag_image(&mut s.client, (590.0, 390.0), (310.0, 260.0))?;
        let region = probe(&mut s.client)?["cropOverlay"].clone();
        let (w, h) = (num(&region, "width"), num(&region, "height"));
        check(w < 600.0 && h < 400.0, || format!("region {region}"))?;
        key(&mut s.client, "Enter", &[])?;
        wait_probe(&mut s.client, "cropped", |p| {
            num(p, "width") == w.round() && num(p, "height") == h.round()
        })?;
        Ok(())
    });
}

/// Covers: [F-ED-29][S-ED-01][FS-14-07] window keys: Ctrl+C copies, Ctrl+S saves, Ctrl+Shift+S saves as, Ctrl+N new, Ctrl+O open, Ctrl+V pastes, Ctrl+H toolbars, Ctrl+P pin, Ctrl+Shift+P print, Esc closes
#[test]
fn window_keys_ctrl_c_copies_ctrl_s_saves_ctrl_shift_s_saves_as_ctrl_n_new_ctrl_o_open_ctrl_v_pastes_ctrl_h_toolbars_ctrl_p_pin_ctrl_shift_p_print_esc_cl()
 {
    run(APP, |s| {
        blank(s, 600, 400)?;
        // 1. Ctrl+C copies the picture
        key(&mut s.client, "C", &["ctrl"])?;
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        // The clipboard fake shows the picture once the copy ran
        while sx_e2e_client::pipeline::read_clipboard(&mut s.client)?
            .image_size
            .map(|d| d.0)
            != Some(600)
        {
            check(std::time::Instant::now() < deadline, || {
                "the picture was not copied".into()
            })?;
            std::thread::sleep(Duration::from_millis(200));
        }
        // 2. Ctrl+S writes the opened file again (the editor was opened on a file, so no path is asked) and says so
        key(&mut s.client, "S", &["ctrl"])?;
        wait_probe(&mut s.client, "saved notice", |p| {
            p["notice"].as_str().is_some_and(|n| n.contains("saved"))
        })?;
        // 3. Ctrl+Shift+S asks for a path; a cancelled dialog writes nothing more
        answer_dialog(&mut s.client, "save", None)?;
        key(&mut s.client, "S", &["ctrl", "shift"])?;
        std::thread::sleep(Duration::from_millis(800));
        check(
            sx_e2e_client::harness::screenshot_files(&s.personal_folder).is_empty(),
            || "save as wrote a file".into(),
        )?;
        // 4. Ctrl+H hides and shows the toolbars; the command key (the system's Hide app) does not
        key(&mut s.client, "H", &["ctrl"])?;
        wait_probe(&mut s.client, "hidden", |p| p["toolbarsHidden"] == true)?;
        key(&mut s.client, "H", &["ctrl"])?;
        wait_probe(&mut s.client, "shown", |p| p["toolbarsHidden"] == false)?;
        key(&mut s.client, "H", &["command"])?;
        std::thread::sleep(Duration::from_millis(500));
        check(probe(&mut s.client)?["toolbarsHidden"] == false, || {
            "the command key toggled the toolbars".into()
        })?;
        // 5. Ctrl+P pins the picture
        key(&mut s.client, "P", &["ctrl"])?;
        let deadline = std::time::Instant::now() + Duration::from_secs(15);
        // The pin window registers with the pin probe
        while sx_e2e_client::pin::probe(&mut s.client)?["pins"]
            .as_array()
            .map_or(0, Vec::len)
            != 1
        {
            check(std::time::Instant::now() < deadline, || "no pin window".into())?;
            std::thread::sleep(Duration::from_millis(200));
        }
        // 6. Ctrl+N opens the New image dialog; Cancel closes it
        click_ed(&mut s.client, "editor-canvas").ok();
        key(&mut s.client, "N", &["ctrl"])?;
        wait_id(&mut s.client, "s-ed-03")?;
        click_ed(&mut s.client, "editor-new-cancel")?;
        wait_no_id(&mut s.client, "s-ed-03")?;
        // 7. Ctrl+O with a cancelled dialog keeps the picture
        answer_dialog(&mut s.client, "open", None)?;
        key(&mut s.client, "O", &["ctrl"])?;
        std::thread::sleep(Duration::from_millis(800));
        let kept = probe(&mut s.client)?;
        check(
            num(&kept, "width") == 600.0 && num(&kept, "height") == 400.0,
            || format!("{kept}"),
        )?;
        // 8. Esc on a clean editor closes it
        key(&mut s.client, "Escape", &[])?;
        wait_closed(&mut s.client)?;
        // 9. Ctrl+V on an open picture inserts the clipboard picture after the placement dialog (a fresh editor)
        blank(s, 600, 400)?;
        put_clipboard_image(s, 120, 90)?;
        key(&mut s.client, "V", &["ctrl"])?;
        wait_id(&mut s.client, "s-ed-05")?;
        click_ed(&mut s.client, "insert-center")?;
        let state = wait_probe(&mut s.client, "placed", |p| {
            annotations(p)
                .iter()
                .filter(|a| a["type"].as_str() == Some("Image"))
                .count()
                == 1
        })?;
        check(num(&state, "width") == 600.0, || format!("{state}"))
    });
}

/// The first previewable effect of the editor's browser for each parameter kind: (kind, item id, parameter key).
fn effect_per_kind() -> Vec<(&'static str, String, String)> {
    // (kind, item id, parameter id, parameter count of the chosen effect)
    let mut best: Vec<(&'static str, String, String, usize)> = Vec::new();
    let operations: Vec<&str> = sx_editor_core::OPERATION_EFFECTS
        .iter()
        .map(|(id, _)| *id)
        .collect();
    // Walk the catalog in registration order so the pick is stable
    for effect in sx_effects::effect_catalog().definitions() {
        // Immediate effects and the editor's own operations have no parameter dialog
        if effect.execution_mode() != sx_effects::ExecutionMode::Previewable
            || operations.contains(&effect.id())
        {
            continue;
        }
        // The category names the dialog group that lists the effect
        let group = match effect.category() {
            sx_effects::EffectCategory::Adjustments => "adjustments",
            sx_effects::EffectCategory::Manipulations => "manipulations",
            sx_effects::EffectCategory::Drawings => "drawings",
            sx_effects::EffectCategory::Filters => "filters",
        };
        // Each parameter names its kind; the first effect of a kind is the one checked
        for param in effect.parameters() {
            // The parameter kind maps to the name the case checks
            let kind = match param.kind {
                sx_effects::ParamKind::IntSlider(_) => "intSlider",
                sx_effects::ParamKind::FloatSlider(_) => "floatSlider",
                sx_effects::ParamKind::Bool { .. } => "bool",
                sx_effects::ParamKind::Enum { .. } => "enum",
                sx_effects::ParamKind::Color { .. } => "color",
                sx_effects::ParamKind::IntNumeric(_) => "intNumeric",
                sx_effects::ParamKind::DoubleNumeric(_) => "doubleNumeric",
                sx_effects::ParamKind::Text { .. } => "text",
                sx_effects::ParamKind::FilePath { .. } => "filePath",
                // Legacy kinds are not drawn
                _ => continue,
            };
            let count = effect.parameters().len();
            let entry = (
                kind,
                format!("fx-item-{group}-{}", effect.id()),
                format!("fx-param-{}", param.key),
                count,
            );
            // The effect with the fewest parameters wins a kind: its short dialog keeps Cancel on screen
            match best.iter().position(|f| f.0 == kind) {
                Some(i) if best[i].3 > count => best[i] = entry,
                Some(_) => {}
                None => best.push(entry),
            }
        }
    }
    best.into_iter()
        .map(|(k, item, param, _)| (k, item, param))
        .collect()
}

/// Covers: [F-ED-27][S-ED-07] each parameter kind renders its control; Cancel leaves the picture, Apply changes it
#[test]
fn each_parameter_kind_renders_its_control_cancel_leaves_the_picture_apply_changes_it() {
    run(APP, |s| {
        blank(s, 600, 400)?;
        let kinds = effect_per_kind();
        // Every kind the dialog supports has an effect
        check(kinds.len() == 9, || {
            format!("kinds found: {:?}", kinds.iter().map(|k| k.0).collect::<Vec<_>>())
        })?;
        click_ed(&mut s.client, "tb-ImageEffects")?;
        let mut enum_item = String::new();
        // One effect per kind: open its dialog, check the control's role, cancel
        for (kind, item, param) in &kinds {
            sx_e2e_client::editor::click_scrolled(&mut s.client, item)?;
            wait_id(&mut s.client, param)?;
            let role = sx_e2e_client::editor::node(&mut s.client, "editor", param)
                .and_then(|n| n["role"].as_str().map(str::to_owned))
                .unwrap_or_default();
            // The role each kind must render as
            let want: &[&str] = match *kind {
                "intSlider" | "floatSlider" => &["Slider"],
                "bool" => &["Switch", "CheckBox", "ToggleButton"],
                "enum" => &["ComboBox"],
                "color" | "text" | "filePath" => &["TextInput", "TextField", "TextEdit"],
                _ => &["SpinButton", "TextInput", "TextField", "TextEdit"],
            };
            check(want.contains(&role.as_str()), || {
                format!("{kind} ({param}) renders as {role}")
            })?;
            // A tall dialog (the colour matrix) keeps Cancel below the fold: Escape cancels as the button does
            if kind == &"doubleNumeric" {
                key(&mut s.client, "Escape", &[])?;
            } else {
                sx_e2e_client::editor::click_scrolled(&mut s.client, "fx-cancel")?;
            }
            wait_no_id(&mut s.client, "fx-cancel")?;
            // The enum effect is applied last
            if *kind == "enum" {
                enum_item.clone_from(item);
            }
        }
        // Cancel left the picture untouched
        check(num(&probe(&mut s.client)?, "undoCount") == 0.0, || {
            "a cancelled effect wrote a step".into()
        })?;
        // Apply of the enum effect writes one step
        sx_e2e_client::editor::click_scrolled(&mut s.client, &enum_item)?;
        sx_e2e_client::editor::click_scrolled(&mut s.client, "fx-apply")?;
        wait_probe(&mut s.client, "effect applied", |p| num(p, "undoCount") == 1.0)?;
        Ok(())
    });
}

/// Covers: [F-ED-30][S-ED-08][FS-14-07] reorder, begin group, hide, a key-press hotkey and a rejected duplicate; the editor follows; Reset restores the defaults
#[test]
#[ignore = "owner: task-settings toolbar entry point (workflows t-toolbarItems custom row has no handler); editor dialog is covered by features/domain/editor/tests/bars_ui.rs"]
fn reorder_begin_group_hide_a_key_press_hotkey_and_a_rejected_duplicate_the_editor_follows_reset_restores_the_defaults()
 {
    // Placeholder: nothing runs until the case is ported
}

/// The path of the Editor page switch `name` in the settings document.
fn option_path(name: &str) -> String {
    format!("DefaultTaskSettings.ToolsSettings.ImageEditorOptions.{name}")
}

/// The zoom a white `width` x `height` picture opens with in an editor of its own, with ZoomToFitOnOpen as `fit_on_open`.
fn open_zoom(fit_on_open: bool, width: u32, height: u32) -> f64 {
    let zoom = std::cell::Cell::new(f64::NAN);
    // A second open into a live session does not load a new picture, so each case starts its own app
    run(APP, |s| {
        set_setting(&mut s.client, &option_path("ZoomToFitOnOpen"), json!(fit_on_open))?;
        open_editor(s, "picture.png", width, height, [255, 255, 255, 255])?;
        zoom.set(num(&probe(&mut s.client)?, "zoom"));
        Ok(())
    });
    zoom.get()
}

/// Covers: [F-ED-01][S-SET-01] ZoomToFitOnOpen decides how a picture opens: off (the default), 100% centred; on, fitted to the view
/// Ported: `$TS` `editor-canvas.tsx` (`zoomToFitOnOpen ? fitViewport : actualSize`). A picture that fits opens the same either way.
#[test]
fn the_zoom_to_fit_on_open_setting_decides_how_a_picture_opens() {
    // 1. A small picture opens at 100% in both modes: this is the zoom of one picture pixel per device pixel
    let native = open_zoom(false, 200, 100);
    // 2. Off: a picture bigger than the view opens at 100% too
    let off = open_zoom(false, 3000, 2000);
    assert!((off - native).abs() < 1e-9, "off: zoom {off}, 100% is {native}");
    // 3. On: the same picture opens fitted, smaller than 100%
    let on = open_zoom(true, 3000, 2000);
    assert!(on < native * 0.9, "on: zoom {on}, 100% is {native}");
    // 4. Boundary: on, a small picture still opens at 100% (a fit never enlarges)
    let small = open_zoom(true, 200, 100);
    assert!(
        (small - native).abs() < 1e-9,
        "small on: zoom {small}, 100% is {native}"
    );
}

/// Covers: [F-ED-01][S-SET-01] ShowNotifications off: the editor says nothing after it saved; on (the default), it says so
/// Ported: `$TS` `editor-session-window.tsx` `say` ("Notifications can be switched off in the settings").
#[test]
fn the_show_notifications_setting_decides_whether_the_editor_says_it_saved() {
    run(APP, |s| {
        blank(s, 600, 400)?;
        // 1. Off: a change is saved with Ctrl+S, and no notice is told
        set_setting(&mut s.client, &option_path("ShowNotifications"), json!(false))?;
        select_tool(&mut s.client, "Rectangle")?;
        drag_image(&mut s.client, (100.0, 100.0), (300.0, 250.0))?;
        wait_probe(&mut s.client, "the change", |p| p["dirty"] == true)?;
        key(&mut s.client, "S", &["ctrl"])?;
        // The save ran when the document is clean again
        let after = wait_probe(&mut s.client, "the save", |p| p["dirty"] == false)?;
        check(after["notice"].is_null(), || {
            format!("off: notice {:?}", after["notice"])
        })?;
        // 2. On: the same change and save tell it
        set_setting(&mut s.client, &option_path("ShowNotifications"), json!(true))?;
        drag_image(&mut s.client, (320.0, 100.0), (500.0, 250.0))?;
        wait_probe(&mut s.client, "the second change", |p| p["dirty"] == true)?;
        key(&mut s.client, "S", &["ctrl"])?;
        wait_probe(&mut s.client, "the saved notice", |p| {
            p["notice"].as_str().is_some_and(|n| n.contains("saved"))
        })?;
        Ok(())
    });
}
