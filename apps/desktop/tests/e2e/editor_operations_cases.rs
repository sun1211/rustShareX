//! Port of `$TS` `editor-operations` e2e (plan P4-04, F-ED-26, FS-14-06): rotate, resize and Continue in the task editor;
//! the saved picture shows the new size.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::time::Duration;
use sx_e2e_client::editor::{
    check, click_ed, click_scrolled, click_until, fill_number, num, run_on_screen, task_editor, wait_id,
    wait_probe,
};
use sx_e2e_client::harness::{screenshot_files, wait_for};

/// The app under test.
const APP: &str = env!("CARGO_BIN_EXE_sharex-desktop");

/// Covers: [F-ED-26][FS-14-06] rotate 90°, resize image, undo and Continue change the saved picture's size
#[test]
fn rotate_90_resize_image_undo_and_continue_change_the_saved_picture_s_size() {
    run_on_screen(APP, "single", |s| {
        // The capture opens the task editor on the 320 x 200 picture and saves it on Continue
        let state = task_editor(s, "AnnotateImage, SaveImageToFile")?;
        check(
            (num(&state, "width"), num(&state, "height")) == (320.0, 200.0),
            || format!("size {state}"),
        )?;
        // 1. Open the sidebar and rotate: 320 x 200 becomes 200 x 320
        click_ed(&mut s.client, "tb-ImageEffects")?;
        wait_id(&mut s.client, "fx-item-favorites-rotate_90_clockwise")?;
        click_scrolled(&mut s.client, "fx-item-favorites-rotate_90_clockwise")?;
        wait_probe(&mut s.client, "rotated", |p| num(p, "width") == 200.0)?;
        // 2. Resize to 100 wide: the locked aspect ratio gives 160 high
        click_scrolled(&mut s.client, "fx-item-favorites-resize_image")?;
        wait_id(&mut s.client, "op-width")?;
        fill_number(&mut s.client, "op-width", "100")?;
        click_ed(&mut s.client, "op-apply")?;
        let resized = wait_probe(&mut s.client, "resized", |p| num(p, "width") == 100.0)?;
        check(num(&resized, "height") == 160.0, || {
            format!("height {}", resized["height"])
        })?;
        // 3. Undo goes back one step
        click_until(&mut s.client, "tb-undo", |p| num(p, "width") == 200.0)?;
        // 4. Resize again, then Continue: the saved picture has the final size
        click_scrolled(&mut s.client, "fx-item-favorites-resize_image")?;
        wait_id(&mut s.client, "op-width")?;
        fill_number(&mut s.client, "op-width", "100")?;
        click_ed(&mut s.client, "op-apply")?;
        wait_probe(&mut s.client, "resized again", |p| num(p, "width") == 100.0)?;
        // Continue ends the session: the editor window goes away
        click_until(&mut s.client, "bb-continue", |p| p["hasPicture"] != true)?;
        let folder = s.personal_folder.clone();
        let files = wait_for(Duration::from_secs(20), "the saved file", || {
            Some(screenshot_files(&folder)).filter(|f| !f.is_empty())
        })?;
        // The saved PNG header holds the width and height big-endian at bytes 16..24
        let bytes = std::fs::read(&files[0]).map_err(|e| e.to_string())?;
        let size = (
            u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]),
            u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]),
        );
        check(size == (100, 160), || format!("saved {size:?}"))
    });
}
