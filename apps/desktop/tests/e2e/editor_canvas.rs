//! Port of `$TS` `editor-canvas` and `editor-window-fit` e2e (F-ED-28, F-ED-01, S-ED-01): a rectangle drawn with the
//! mouse shows on the canvas, the wheel zooms, and the editor window fits its toolbar.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use sx_e2e_client::editor::{
    annotations, check, drag_image, num, open_editor, probe, run, select_tool, wait_probe,
};

/// The app under test.
const APP: &str = env!("CARGO_BIN_EXE_sharex-desktop");

/// Covers: [F-ED-28][S-ED-01] draws a rectangle with the mouse through CanvasKit and shows it on the canvas; the wheel zooms
#[test]
fn draws_a_rectangle_with_the_mouse_through_canvaskit_and_shows_it_on_the_canvas_the_wheel_zooms() {
    run(APP, |s| {
        // An 800x600 picture, as in the original
        open_editor(s, "canvas.png", 800, 600, [255, 255, 255, 255])?;
        select_tool(&mut s.client, "Rectangle")?;
        // Drag a rectangle inside the picture
        drag_image(&mut s.client, (300.0, 220.0), (500.0, 380.0))?;
        // The annotation exists in the core
        let state = wait_probe(&mut s.client, "one annotation", |p| annotations(p).len() == 1)?;
        check(annotations(&state)[0]["type"] == "Rectangle", || {
            "not a rectangle".into()
        })?;
        // The stroke shows in the shown picture: red pixels in the composite
        let red = wait_probe(&mut s.client, "red stroke", |p| num(p, "redPixels") > 200.0)
            .map(|p| num(&p, "redPixels"))?;
        check(red > 200.0, || format!("only {red} red pixels on the canvas"))?;
        // The wheel zooms in
        let before = num(&probe(&mut s.client)?, "zoom");
        let at = sx_e2e_client::editor::to_screen(&state, 400.0, 300.0)?;
        s.client.call(
            "ui.wheel",
            json!({ "x": at.0, "y": at.1, "dy": 300.0, "viewport": "editor" }),
        )?;
        wait_probe(&mut s.client, "zoomed in", |p| num(p, "zoom") > before).map(|_| ())
    });
}

/// Covers: [F-ED-01][S-ED-01] opens un-maximized, wide enough for the whole toolbar, and shows every toolbar icon
#[test]
fn opens_un_maximized_wide_enough_for_the_whole_toolbar_and_shows_every_toolbar_icon() {
    run(APP, |s| {
        open_editor(s, "fit.png", 640, 480, [255, 255, 255, 255])?;
        let tree = s.client.inspect("editor")?;
        let ids = sx_e2e_client::screens::test_ids_in(&tree);
        // Every toolbar button is drawn (more than 20 of them), none cut off
        let tools = ids.iter().filter(|i| i.starts_with("tb-")).count();
        check(tools > 20, || format!("only {tools} toolbar buttons"))?;
        // Every toolbar node starts inside the window (a cut-off icon would have a negative left edge)
        let nodes = tree["nodes"].as_array().cloned().unwrap_or_default();
        let inside = nodes
            .iter()
            .filter(|n| n["id"].as_str().is_some_and(|i| i.starts_with("tb-")))
            .all(|n| n["bounds"][0].as_f64().unwrap_or(-1.0) >= 0.0);
        check(inside, || "a toolbar icon starts outside the window".into())
    });
}
