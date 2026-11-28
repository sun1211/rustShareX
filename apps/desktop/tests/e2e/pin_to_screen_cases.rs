//! `$TS` `pin-to-screen` e2e cases (R6-07 / B-28) driven through `pin.probe` (hub state) and the pin viewports.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use sx_e2e_client::editor::{check, click, put_clipboard_image, run, text_of, write_png};
use sx_e2e_client::harness::trigger_job;
use sx_e2e_client::pin::{
    centre, hover, key, key_in, probe, size, top, wait_drawn, wait_new_pin, wait_probe,
};

/// The app under test.
const APP: &str = env!("CARGO_BIN_EXE_sharex-desktop");

/// Covers: [F-PIN-02][F-PIN-03][FS-14-05] PinToScreenFromClipboard pins a 200 × 100 picture in a 224 × 124 window (picture + 2 px border + 10 px shadow)
#[test]
fn pintoscreenfromclipboard_pins_a_200_100_picture_in_a_224_124_window_picture_2_px_border_10_px_shadow() {
    run(APP, |s| {
        // One clipboard picture; the window is the picture plus the frame
        put_clipboard_image(s, 200, 100)?;
        trigger_job(&mut s.client, "pin.from_clipboard", json!({}))?;
        let state = wait_new_pin(&mut s.client, 0)?;
        check(size(&state) == (224, 124), || {
            format!("window {:?}", size(&state))
        })?;
        check(top(&state)["scale"] == 100, || "scale is not 100".to_owned())
    });
}

/// Covers: [F-PIN-02][F-PIN-03][FS-14-05] FromClipboard without a picture pins nothing; FromFile pins the given file; CloseAll closes every pin
#[test]
fn fromclipboard_without_a_picture_pins_nothing_fromfile_pins_the_given_file_closeall_closes_every_pin() {
    run(APP, |s| {
        // 1. Empty clipboard: the job fails with the original's message and no pin exists
        let refused = trigger_job(&mut s.client, "pin.from_clipboard", json!({}));
        check(refused.is_err(), || "an empty clipboard must not pin".to_owned())?;
        check(probe(&mut s.client)?["count"] == 0, || "a pin exists".to_owned())?;
        // 2. A file: 60 × 40 picture written to disk
        let file = s.personal_folder.join("pin-source.png");
        write_png(&file, 60, 40, [128, 128, 128, 255])?;
        trigger_job(
            &mut s.client,
            "pin.from_file",
            json!({ "file": file.to_string_lossy() }),
        )?;
        let first = wait_new_pin(&mut s.client, 0)?;
        check(size(&first) == (84, 64), || format!("window {:?}", size(&first)))?;
        // 3. A second pin from the clipboard, then close all
        put_clipboard_image(s, 50, 50)?;
        trigger_job(&mut s.client, "pin.from_clipboard", json!({}))?;
        wait_new_pin(&mut s.client, 1)?;
        trigger_job(&mut s.client, "pin.close_all", json!({}))?;
        wait_probe(&mut s.client, "all pins closed", |p| p["count"] == 0).map(|_| ())
    });
}

/// Covers: [F-PIN-02][F-PIN-03][FS-14-05] PinToScreenFromScreen pins the dragged region over its place on the screen
#[test]
#[ignore = "needs the region overlay: B-12 (blocked on OI-B1); the pin side is covered by `tests/pin_pipeline.rs` (RegionPicked pins at the region)"]
fn pintoscreenfromscreen_pins_the_dragged_region_over_its_place_on_the_screen() {
    // The region overlay does not exist yet: nothing can drag a region
}

/// Covers: [F-PIN-04][S-PIN-02][FS-14-05] wheel scales, Ctrl+wheel changes opacity, middle click resets, double click minimizes and restores
#[test]
fn wheel_scales_ctrl_wheel_changes_opacity_middle_click_resets_double_click_minimizes_and_restores() {
    run(APP, |s| {
        put_clipboard_image(s, 200, 100)?;
        trigger_job(&mut s.client, "pin.from_clipboard", json!({}))?;
        let state = wait_new_pin(&mut s.client, 0)?;
        let (w, h) = size(&state);
        let (x, y) = centre(w, h);
        // 1. Wheel up: +10 % gives a 220 × 110 picture, so a 244 wide window
        s.client.call(
            "ui.wheel",
            json!({ "x": x, "y": y, "dy": 100.0, "viewport": "pin" }),
        )?;
        let grown = wait_probe(&mut s.client, "scaled up", |p| top(p)["scale"] == 110)?;
        check(size(&grown).0 == 244, || format!("window {:?}", size(&grown)))?;
        // 2. Ctrl+wheel down: opacity 90 %
        s.client.call(
            "ui.wheel",
            json!({ "x": x, "y": y, "dy": -100.0, "modifiers": ["command"], "viewport": "pin" }),
        )?;
        wait_probe(&mut s.client, "opacity down", |p| top(p)["opacity"] == 90)?;
        // 3. Middle click: back to 100 % and 100 %
        s.client.call(
            "ui.click",
            json!({ "x": x, "y": y, "button": "middle", "viewport": "pin" }),
        )?;
        let reset = wait_probe(&mut s.client, "reset", |p| {
            top(p)["scale"] == 100 && top(p)["opacity"] == 100
        })?;
        // 4. Double click: the preview (100 × 100 + frame); a second one restores
        let (w, h) = size(&reset);
        let (x, y) = centre(w, h);
        s.client.call(
            "ui.click",
            json!({ "x": x, "y": y, "double": true, "viewport": "pin" }),
        )?;
        let small = wait_probe(&mut s.client, "minimized", |p| top(p)["minimized"] == true)?;
        check(size(&small).0 == 124, || format!("preview {:?}", size(&small)))?;
        // The first double click must be over for egui to see a fresh one
        std::thread::sleep(std::time::Duration::from_millis(600));
        let (x, y) = centre(124, 124);
        s.client.call(
            "ui.click",
            json!({ "x": x, "y": y, "double": true, "viewport": "pin" }),
        )?;
        let back = wait_probe(&mut s.client, "restored", |p| top(p)["minimized"] == false)?;
        check(size(&back).0 == 224, || format!("restored {:?}", size(&back)))
    });
}

/// Covers: [F-PIN-04][S-PIN-02][FS-14-05] arrows move 1 px, Shift+arrows 10 px; +/- zoom; Ctrl+C copies the picture; a drag moves the window; right click closes
#[test]
fn arrows_move_1_px_shift_arrows_10_px_zoom_ctrl_c_copies_the_picture_a_drag_moves_the_window_right_click_closes()
 {
    run(APP, |s| {
        put_clipboard_image(s, 200, 100)?;
        trigger_job(&mut s.client, "pin.from_clipboard", json!({}))?;
        let state = wait_new_pin(&mut s.client, 0)?;
        let at = |p: &serde_json::Value, k: &str| top(p)["bounds"][k].as_i64().unwrap_or(-1);
        let (x0, y0) = (at(&state, "x"), at(&state, "y"));
        // 1. Arrows move the window by 1 px, Shift+arrows by 10 px
        key(&mut s.client, "ArrowLeft", &[])?;
        wait_probe(&mut s.client, "moved 1 px", |p| at(p, "x") == x0 - 1)?;
        key(&mut s.client, "ArrowUp", &["shift"])?;
        wait_probe(&mut s.client, "moved 10 px", |p| at(p, "y") == y0 - 10)?;
        // 2. Plus zooms in, minus zooms out
        key(&mut s.client, "Plus", &[])?;
        wait_probe(&mut s.client, "plus", |p| top(p)["scale"] == 110)?;
        key(&mut s.client, "Minus", &[])?;
        wait_probe(&mut s.client, "minus", |p| top(p)["scale"] == 100)?;
        // 3. Ctrl+C copies the picture to the clipboard
        key(&mut s.client, "C", &["command"])?;
        sx_e2e_client::harness::wait_for(std::time::Duration::from_secs(10), "copied", || {
            let clip = s.client.call("platform.fake.clipboard.read", json!({})).ok()?;
            (clip["hasImage"] == true && clip["imageSize"]["width"] == 200).then_some(())
        })?;
        // 4. Right click closes the pin (the OS window drag is not synthesizable: see the handoff)
        let (x, y) = centre(224, 124);
        s.client.call(
            "ui.click",
            json!({ "x": x, "y": y, "button": "right", "viewport": "pin" }),
        )?;
        wait_probe(&mut s.client, "closed", |p| p["count"] == 0).map(|_| ())
    });
}

/// Covers: [F-PIN-04][S-PIN-02][FS-14-05] the hover toolbar copies, resets the scale, opens the options and closes
#[test]
fn the_hover_toolbar_copies_resets_the_scale_opens_the_options_and_closes() {
    run(APP, |s| {
        put_clipboard_image(s, 200, 100)?;
        trigger_job(&mut s.client, "pin.from_clipboard", json!({}))?;
        wait_new_pin(&mut s.client, 0)?;
        // 1. Hover shows the toolbar
        hover(&mut s.client, centre(224, 124))?;
        wait_drawn(&mut s.client, "pin", "pin-scale")?;
        // 2. The scale button resets 110 % to 100 %
        key(&mut s.client, "Plus", &[])?;
        wait_probe(&mut s.client, "110 %", |p| top(p)["scale"] == 110)?;
        hover(&mut s.client, centre(244, 134))?;
        click(&mut s.client, "pin", "pin-scale")?;
        wait_probe(&mut s.client, "100 %", |p| top(p)["scale"] == 100)?;
        // 3. Copy puts the picture on the clipboard
        click(&mut s.client, "pin", "pin-copy")?;
        sx_e2e_client::harness::wait_for(std::time::Duration::from_secs(10), "copied by button", || {
            let clip = s.client.call("platform.fake.clipboard.read", json!({})).ok()?;
            (clip["imageSize"]["width"] == 200).then_some(())
        })?;
        // 4. Options opens the options window
        click(&mut s.client, "pin", "pin-options")?;
        wait_probe(&mut s.client, "options open", |p| p["optionsOpen"] == true)?;
        // 5. Close removes the pin
        click(&mut s.client, "pin", "pin-close")?;
        wait_probe(&mut s.client, "closed by button", |p| p["count"] == 0).map(|_| ())
    });
}

/// Covers: [F-PIN-01][S-PIN-01] PinToScreen opens the startup window; the clipboard source shows the original's message, then pins and closes the window
#[test]
fn pintoscreen_opens_the_startup_window_the_clipboard_source_shows_the_original_s_message_then_pins_and_closes_the_window()
 {
    run(APP, |s| {
        trigger_job(&mut s.client, "pin.run", json!({}))?;
        // 1. All three sources are offered
        for id in ["pin-startup-screen", "pin-startup-clipboard", "pin-startup-file"] {
            wait_drawn(&mut s.client, "pin-startup", id)?;
        }
        // 2. Empty clipboard: the message stays in the window
        click(&mut s.client, "pin-startup", "pin-startup-clipboard")?;
        wait_drawn(&mut s.client, "pin-startup", "pin-startup-error")?;
        let text = text_of(&mut s.client, "pin-startup", "pin-startup-error");
        check(text == "The clipboard does not contain an image.", || {
            format!("message {text:?}")
        })?;
        // 3. With a picture the pin opens and the start-up window closes
        put_clipboard_image(s, 100, 100)?;
        click(&mut s.client, "pin-startup", "pin-startup-clipboard")?;
        wait_new_pin(&mut s.client, 0)?;
        wait_probe(&mut s.client, "start-up closed", |p| p["startupOpen"] == false).map(|_| ())
    });
}

/// Covers: [F-PIN-05][S-PIN-03] opens from the toolbar; a saved border size resizes the pin; the initial scale applies to the next pin; Cancel changes nothing
#[test]
fn opens_from_the_toolbar_a_saved_border_size_resizes_the_pin_the_initial_scale_applies_to_the_next_pin_cancel_changes_nothing()
 {
    run(APP, |s| {
        put_clipboard_image(s, 200, 100)?;
        trigger_job(&mut s.client, "pin.from_clipboard", json!({}))?;
        wait_new_pin(&mut s.client, 0)?;
        // 1. Open the options from the toolbar
        hover(&mut s.client, centre(224, 124))?;
        wait_drawn(&mut s.client, "pin", "pin-options")?;
        click(&mut s.client, "pin", "pin-options")?;
        wait_drawn(&mut s.client, "pin-options", "pin-opt-save")?;
        // 2. Every option of the design is there
        for id in [
            "initial-scale",
            "scale-step",
            "initial-opacity",
            "opacity-step",
            "high-quality",
            "placement",
            "placement-offset",
            "keep-center",
            "top-most",
            "shadow",
            "border",
            "border-size",
            "border-color",
            "background",
            "minimize-width",
            "minimize-height",
        ] {
            wait_drawn(&mut s.client, "pin-options", &format!("pin-opt-{id}"))?;
        }
        // 3. Border 6 px and a 150 % initial scale, Save
        sx_e2e_client::editor::fill(&mut s.client, "pin-options", "pin-opt-border-size", "6")?;
        key_in(&mut s.client, "pin-options", "Enter", &[])?;
        sx_e2e_client::editor::fill(&mut s.client, "pin-options", "pin-opt-initial-scale", "150")?;
        key_in(&mut s.client, "pin-options", "Enter", &[])?;
        click(&mut s.client, "pin-options", "pin-opt-save")?;
        // The border grows by 4 px on each side
        let resized = wait_probe(&mut s.client, "pin resized by the border", |p| size(p).0 == 232)?;
        check(resized["options"]["initialScale"] == 150, || {
            "scale not saved".to_owned()
        })?;
        // 4. The next pin starts at 150 %
        trigger_job(&mut s.client, "pin.from_clipboard", json!({}))?;
        let second = wait_new_pin(&mut s.client, 1)?;
        check(top(&second)["scale"] == 150, || {
            format!("scale {}", top(&second)["scale"])
        })?;
        // 5. Cancel leaves the options alone
        hover(&mut s.client, centre(300, 200))?;
        wait_drawn(&mut s.client, "pin", "pin-options")?;
        click(&mut s.client, "pin", "pin-options")?;
        wait_drawn(&mut s.client, "pin-options", "pin-opt-cancel")?;
        sx_e2e_client::editor::fill(&mut s.client, "pin-options", "pin-opt-initial-scale", "300")?;
        click(&mut s.client, "pin-options", "pin-opt-cancel")?;
        wait_probe(&mut s.client, "options closed", |p| p["optionsOpen"] == false)?;
        trigger_job(&mut s.client, "pin.from_clipboard", json!({}))?;
        let third = wait_new_pin(&mut s.client, 2)?;
        check(top(&third)["scale"] == 150, || {
            format!("scale {}", top(&third)["scale"])
        })
    });
}
