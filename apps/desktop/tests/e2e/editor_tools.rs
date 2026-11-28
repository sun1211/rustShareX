//! Port of `$TS` `editor-tools` e2e (plan P4-02): tool buttons and hotkeys, the options bar writing the style and the saved
//! options, undo and redo. The toolbar customization of the task settings window is ignored with its owner named.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::time::Duration;
use sx_e2e_client::editor::{
    annotations, blank, check, click_ed, click_until, drag_image, key, num, probe, run, select_option,
    select_tool, wait_id, wait_probe,
};
use sx_e2e_client::harness::wait_for;

/// The app under test.
const APP: &str = env!("CARGO_BIN_EXE_sharex-desktop");

/// Covers: [F-ED-05][F-ED-06][F-ED-07][S-ED-01] tool buttons and hotkeys select tools; the options bar styles the next shape; options are saved
#[test]
fn tool_buttons_and_hotkeys_select_tools_the_options_bar_styles_the_next_shape_options_are_saved() {
    run(APP, |s| {
        blank(s, 600, 400)?;
        // 1. Rectangle by button, then Ellipse by hotkey
        select_tool(&mut s.client, "Rectangle")?;
        check(probe(&mut s.client)?["tool"] == "Rectangle", || {
            "Rectangle by button".into()
        })?;
        key(&mut s.client, "E", &[])?;
        wait_probe(&mut s.client, "Ellipse by hotkey", |p| p["tool"] == "Ellipse")?;
        select_tool(&mut s.client, "Rectangle")?;
        // 2. The Rectangle options: a green border, thickness 10
        click_ed(&mut s.client, "opt-border-color")?;
        wait_id(&mut s.client, "opt-border-color-swatch-#22C55E")?;
        click_ed(&mut s.client, "opt-border-color-swatch-#22C55E")?;
        wait_probe(&mut s.client, "green border", |p| {
            p["style"]["selectedColor"] == "#22C55E"
        })?;
        // The colour panel stays open until the trigger is pressed again: closed so it does not cover the canvas
        click_ed(&mut s.client, "opt-border-color")?;
        select_option(&mut s.client, "opt-thickness", "10")?;
        // The style follows the pick before the shape is drawn
        wait_probe(&mut s.client, "thickness 10", |p| {
            p["style"]["strokeWidth"] == 10.0
        })?;
        // 3. The next rectangle carries the style
        drag_image(&mut s.client, (220.0, 140.0), (380.0, 260.0))?;
        let drawn = wait_probe(&mut s.client, "the rectangle", |p| !annotations(p).is_empty())?;
        let shape = &annotations(&drawn)[0];
        check(
            shape["full"]["StrokeColor"]
                .as_str()
                .is_some_and(|c| c.eq_ignore_ascii_case("#22C55E"))
                && shape["full"]["StrokeWidth"] == 10.0,
            || format!("the shape's style: {shape}"),
        )?;
        // 4. Undo and redo through the toolbar
        click_until(&mut s.client, "tb-undo", |p| annotations(p).is_empty())?;
        click_until(&mut s.client, "tb-redo", |p| annotations(p).len() == 1)?;
        check(num(&probe(&mut s.client)?, "redoCount") == 0.0, || {
            "redo count".into()
        })?;
        // 5. The options are saved to ApplicationConfig.json (ImageEditorOptions of the default tools settings)
        let file = s.personal_folder.join("ApplicationConfig.json");
        wait_for(Duration::from_secs(15), "the options saved", || {
            let saved: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(&file).ok()?).ok()?;
            let options = &saved["DefaultTaskSettings"]["ToolsSettings"]["ImageEditorOptions"];
            // The border colour and the thickness both reached the file
            (options["BorderColorHex"]
                .as_str()
                .is_some_and(|c| c.eq_ignore_ascii_case("#22C55E"))
                && options["Thickness"] == 10.0)
                .then_some(())
        })?;
        wait_id(&mut s.client, "tb-Rectangle")
    });
}

/// Covers: [F-ED-05][F-ED-06][F-ED-07][S-ED-01] the toolbar customization in the task settings hides a tool in the editor
#[test]
#[ignore = "owner: task-settings toolbar entry point (workflows t-toolbarItems custom row has no handler); the editor's dialog is covered by features/domain/editor/tests/bars_ui.rs"]
fn the_toolbar_customization_in_the_task_settings_hides_a_tool_in_the_editor() {
    panic!("the task settings window cannot open the toolbar dialog yet");
}
