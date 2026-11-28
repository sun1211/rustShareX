//! Port of `$TS` `editor-window` e2e (plan P4-06): the AnnotateImage after-capture round trip: draw, Continue, and the
//! saved file holds the annotation; Cancel stops the task.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::time::Duration;
use sx_e2e_client::editor::{
    check, click_ed, core, drag_image, num, probe, run_on_screen, select_tool, task_editor, wait_id,
    wait_probe,
};
use sx_e2e_client::harness::{screenshot_files, wait_for};
use sx_e2e_client::pipeline::configure_pipeline;

/// The app under test.
const APP: &str = env!("CARGO_BIN_EXE_sharex-desktop");

/// Draws the big red rectangle across the middle of the task picture.
fn draw_red_rectangle(s: &mut sx_e2e_client::session::Session) -> Result<(), String> {
    select_tool(&mut s.client, "Rectangle")?;
    core(
        &mut s.client,
        json!({ "op": "style", "selectedColor": "#FF0000", "strokeWidth": 20.0 }),
    )?;
    let state = probe(&mut s.client)?;
    // The picture centre; the drag spans 120 x 80 picture pixels around it
    let (cx, cy) = (num(&state, "width") / 2.0, num(&state, "height") / 2.0);
    drag_image(&mut s.client, (cx - 60.0, cy - 40.0), (cx + 60.0, cy + 40.0))?;
    wait_probe(&mut s.client, "the rectangle", |p| {
        !sx_e2e_client::editor::annotations(p).is_empty()
    })
    .map(|_| ())
}

/// Continue ends the session; the saved file of the screenshots folder is returned.
fn continue_and_wait_file(s: &mut sx_e2e_client::session::Session) -> Result<std::path::PathBuf, String> {
    // Continue hands the picture back to the task, which saves it
    click_ed(&mut s.client, "bb-continue")?;
    let folder = s.personal_folder.clone();
    // The save runs on the task's thread: poll until the file shows
    let files = wait_for(Duration::from_secs(20), "the saved file", || {
        Some(screenshot_files(&folder)).filter(|f| !f.is_empty())
    })?;
    Ok(files[0].clone())
}

/// How many pixels of the picture `near_red` accepts (RGBA bytes).
fn count_red(rgba: &[u8], near_red: impl Fn(&[u8]) -> bool) -> usize {
    rgba.as_chunks::<4>()
        .0
        .iter()
        .filter(|p| near_red(&p[..]))
        .count()
}

/// Covers: [F-ED-01][F-PIPE-04][F-PIPE-08][FS-14-01] draw a rectangle, Continue: the saved file contains the annotation
#[test]
fn draw_a_rectangle_continue_the_saved_file_contains_the_annotation() {
    run_on_screen(APP, "single", |s| {
        configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
        task_editor(s, "AnnotateImage, SaveImageToFile")?;
        // 1. Task mode: Continue and Cancel instead of the action group
        wait_id(&mut s.client, "bb-cancel")?;
        draw_red_rectangle(s)?;
        // 2. Continue returns the picture to the task, which saves it
        let file = continue_and_wait_file(s)?;
        let img = image::open(&file).map_err(|e| e.to_string())?.to_rgba8();
        // The stroke is pure red somewhere; the fixture itself has none
        let red = count_red(img.as_raw(), |p| p[0] == 255 && p[1] == 0 && p[2] == 0);
        check(red > 200, || format!("only {red} pure red pixels"))
    });
}

/// Covers: [F-ED-01][F-PIPE-04][F-PIPE-08][FS-14-01][PS-20] the same round trip with a JPEG plan: Continue hands the pixels over, the host encodes them once as JPEG, and the annotation is in the file
#[test]
fn the_same_round_trip_with_a_jpeg_plan_continue_hands_the_pixels_over_the_host_encodes_them_once_as_jpeg_and_the_annotation_is_in_the_file()
 {
    run_on_screen(APP, "single", |s| {
        configure_pipeline(
            &mut s.client,
            &s.personal_folder,
            &json!({ "imageFormat": "JPEG" }),
        )?;
        task_editor(s, "AnnotateImage, SaveImageToFile")?;
        draw_red_rectangle(s)?;
        let file = continue_and_wait_file(s)?;
        let bytes = std::fs::read(&file).map_err(|e| e.to_string())?;
        // A JPEG file: the extension and the start marker FF D8 FF
        check(
            file.extension().is_some_and(|e| e == "jpg") && bytes.starts_with(&[0xff, 0xd8, 0xff]),
            || format!("not a JPEG: {file:?}"),
        )?;
        let img = image::load_from_memory(&bytes)
            .map_err(|e| e.to_string())?
            .to_rgba8();
        // JPEG is lossy: a pixel is red when its red channel is high and the others are low
        let red = count_red(img.as_raw(), |p| p[0] > 200 && p[1] < 60 && p[2] < 60);
        check(red > 200, || format!("only {red} reddish pixels"))
    });
}

/// Covers: [F-ED-01][F-PIPE-04][F-PIPE-08][FS-14-01] Cancel stops the task: nothing is saved
#[test]
fn cancel_stops_the_task_nothing_is_saved() {
    run_on_screen(APP, "single", |s| {
        configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
        task_editor(s, "AnnotateImage, SaveImageToFile")?;
        click_ed(&mut s.client, "bb-cancel")?;
        wait_probe(&mut s.client, "the editor left", |p| p["hasPicture"] != true)?;
        // Give a (wrong) save time to land
        std::thread::sleep(Duration::from_millis(800));
        let saved = screenshot_files(&s.personal_folder).len();
        check(saved == 0, || format!("{saved} file(s) saved"))
    });
}
