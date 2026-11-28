//! Port of `$TS` `editor-annotations` e2e (plan P4-03): draw shapes with the mouse, move one, type text in the inline
//! box, use the context menu, undo / redo, then Continue and read the saved PNG.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::time::Duration;
use sx_e2e_client::editor::{
    annotations, check, click_ed, click_image, click_until, core, drag_image, key, right_click_image,
    run_on_screen, select_tool, task_editor, wait_id, wait_probe,
};
use sx_e2e_client::harness::{screenshot_files, wait_for};
use sx_e2e_client::pipeline::configure_pipeline;

/// The app under test.
const APP: &str = env!("CARGO_BIN_EXE_sharex-desktop");

/// How many pixels of `img` inside the area are pure red.
fn red_in(img: &image::RgbaImage, (x0, y0, x1, y1): (u32, u32, u32, u32)) -> usize {
    let mut n = 0;
    // Every pixel of the area is tested
    for y in y0..y1.min(img.height()) {
        for x in x0..x1.min(img.width()) {
            // Pure red is the stroke colour of the case
            if img.get_pixel(x, y).0[..3] == [255, 0, 0] {
                n += 1;
            }
        }
    }
    n
}

/// Covers: [F-ED-05][F-ED-06][F-ED-11][F-ED-25][FS-14-06] draws, moves, edits text and undoes; the saved picture shows the result
#[test]
fn draws_moves_edits_text_and_undoes_the_saved_picture_shows_the_result() {
    run_on_screen(APP, "single", |s| {
        configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
        task_editor(s, "AnnotateImage, SaveImageToFile")?;
        // 1. A big red rectangle (top-left area of the 320x200 fixture)
        select_tool(&mut s.client, "Rectangle")?;
        core(
            &mut s.client,
            json!({ "op": "style", "selectedColor": "#FF0000", "strokeWidth": 6.0 }),
        )?;
        wait_probe(&mut s.client, "the style", |p| p["style"]["strokeWidth"] == 6.0)?;
        drag_image(&mut s.client, (20.0, 20.0), (120.0, 80.0))?;
        wait_probe(&mut s.client, "the rectangle", |p| annotations(p).len() == 1)?;
        // 2. Move it 60 px to the right with the Select tool, grabbing the top edge between two handles
        select_tool(&mut s.client, "Select")?;
        drag_image(&mut s.client, (95.0, 20.0), (155.0, 20.0))?;
        let moved = wait_probe(&mut s.client, "the moved rectangle", |p| {
            annotations(p)
                .first()
                .is_some_and(|a| a["x"].as_f64().unwrap_or(0.0) > 70.0)
        })?;
        check(annotations(&moved).len() == 1, || {
            "the move added an annotation".into()
        })?;
        // 3. A text: the inline box appears, Ctrl+Enter finishes it
        select_tool(&mut s.client, "Text")?;
        click_image(&mut s.client, (40.0, 120.0))?;
        wait_id(&mut s.client, "inline-text")?;
        s.client
            .call("ui.text", json!({ "text": "Hi", "viewport": "editor" }))?;
        std::thread::sleep(Duration::from_millis(300));
        key(&mut s.client, "Enter", &["ctrl"])?;
        let both = wait_probe(&mut s.client, "the text", |p| annotations(p).len() == 2)?;
        let types: Vec<_> = annotations(&both).iter().map(|a| a["type"].clone()).collect();
        check(types == [json!("Rectangle"), json!("Text")], || {
            format!("types {types:?}")
        })?;
        // 4. Undo removes the text, redo brings it back
        click_until(&mut s.client, "tb-undo", |p| annotations(p).len() == 1)?;
        click_until(&mut s.client, "tb-redo", |p| annotations(p).len() == 2)?;
        // 5. Right click opens the context menu; Duplicate adds a third annotation
        core(&mut s.client, json!({ "op": "select", "index": 0 }))?;
        select_tool(&mut s.client, "Select")?;
        right_click_image(&mut s.client, (155.0, 20.0))?;
        wait_id(&mut s.client, "editor-menu")?;
        click_ed(&mut s.client, "duplicate")?;
        wait_probe(&mut s.client, "the duplicate", |p| annotations(p).len() == 3)?;
        // 6. Continue: the saved picture has red stroke pixels where the rectangle was moved to (x >= 80)
        click_ed(&mut s.client, "bb-continue")?;
        let folder = s.personal_folder.clone();
        let files = wait_for(Duration::from_secs(20), "the saved file", || {
            Some(screenshot_files(&folder)).filter(|f| !f.is_empty())
        })?;
        let img = image::open(&files[0]).map_err(|e| e.to_string())?.to_rgba8();
        let (left, right) = (red_in(&img, (0, 0, 70, 90)), red_in(&img, (80, 0, 260, 130)));
        check(left == 0, || {
            format!("{left} red pixels remain where the rectangle started")
        })?;
        check(right > 200, || {
            format!("only {right} red pixels where the rectangle moved to")
        })
    });
}
