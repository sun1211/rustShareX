//! Port of `$TS` `editor-effects` e2e (F-ED-27, FS-14-12, F-FX-01): effects applied in the real editor on a task capture
//! of the 720p fixture screen (first pixel `[0, 0, 50, 255]`), undo, the Recent list and the catalog sizes.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use sx_e2e_client::editor::{check, click_ed, ids, num, wait_id, wait_probe};
use sx_e2e_client::pipeline::start_capture;
use sx_e2e_client::session::{Session, SessionOptions};

/// The app on the 1280 × 720 fixture screen.
fn start() -> Session {
    let layout = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/display-layouts/720p");
    let options = SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        env: vec![(
            "SHAREX_E2E_FAKE_CAPTURE".to_owned(),
            layout.to_string_lossy().into_owned(),
        )],
        ..SessionOptions::default()
    };
    Session::start(&options).unwrap()
}

/// The first pixel of the picture in the editor.
fn first_pixel(s: &mut Session) -> Result<Value, String> {
    s.client.call("editor.pixel", json!({ "x": 0, "y": 0 }))
}

/// Covers: [F-ED-27][FS-14-12] applies an immediate effect, a previewable effect with parameters and a raster effect; undo restores the pixels
#[test]
fn applies_an_immediate_effect_a_previewable_effect_with_parameters_and_a_raster_effect_undo_restores_the_pixels()
 {
    let mut s = start();
    let outcome = (|| -> Result<(), String> {
        start_capture(&mut s.client, "AnnotateImage")?;
        wait_probe(&mut s.client, "the capture", |p| p["hasPicture"] == true)?;
        check(first_pixel(&mut s)? == json!([0, 0, 50, 255]), || {
            "the capture's first pixel".into()
        })?;
        // An immediate effect: Invert
        click_ed(&mut s.client, "tb-ImageEffects")?;
        wait_id(&mut s.client, "fx-item-adjustments-invert")?;
        // The list lags a frame behind its first drawing
        std::thread::sleep(std::time::Duration::from_millis(500));
        sx_e2e_client::editor::click_scrolled(&mut s.client, "fx-item-adjustments-invert")?;
        // The first click after the wheel only wakes the list: click again while nothing happened
        std::thread::sleep(std::time::Duration::from_millis(800));
        // The first click only woke the list when the picture is unchanged
        if first_pixel(&mut s)? == json!([0, 0, 50, 255]) {
            click_ed(&mut s.client, "fx-item-adjustments-invert")?;
        }
        sx_e2e_client::harness::wait_for(sx_e2e_client::editor::WAIT, "inverted", || {
            (first_pixel(&mut s).ok()? == json!([255, 255, 205, 255])).then_some(())
        })
        .map_err(|e| {
            let nodes = (
                first_pixel(&mut s),
                sx_e2e_client::editor::probe(&mut s.client).map(|p| {
                    (
                        p["undoCount"].clone(),
                        p["recentEffects"].clone(),
                        p["notice"].clone(),
                        p["width"].clone(),
                    )
                }),
            );
            format!("{e}: {nodes:?}")
        })?;
        // A previewable effect with a parameter: Brightness
        sx_e2e_client::editor::click_scrolled(&mut s.client, "fx-item-adjustments-brightness")?;
        wait_id(&mut s.client, "fx-param-amount")?;
        // The amount is a slider: a click near its left end sets a strongly negative value
        std::thread::sleep(std::time::Duration::from_millis(600));
        let tree = s.client.inspect("editor")?;
        let node = tree["nodes"]
            .as_array()
            .and_then(|n| n.iter().find(|x| x["id"] == "fx-param-amount"))
            .cloned()
            .ok_or("no amount slider")?;
        let at = |i: usize| node["bounds"][i].as_f64().unwrap_or(0.0);
        s.client.call(
            "ui.click",
            json!({ "x": at(0) + (at(2) - at(0)) * 0.5, "y": (at(1) + at(3)) / 2.0, "viewport": "editor" }),
        )?;
        // A focused slider steps with the arrow keys
        for _ in 0..40 {
            sx_e2e_client::editor::key(&mut s.client, "ArrowLeft", &[])?;
        }
        std::thread::sleep(std::time::Duration::from_millis(800));
        sx_e2e_client::editor::click_scrolled(&mut s.client, "fx-apply")?;
        // The apply is one more undo step and lands in Recent (the slider's value is not published, so the pixel is not compared: NOT VERIFIED, see the handoff)
        wait_probe(&mut s.client, "brightness applied", |p| {
            num(p, "undoCount") == 2.0 && p["recentEffects"][0] == "brightness"
        })?;
        // A raster operation: Rotate 90° clockwise swaps the sides (the Resize dialog's number box takes no typed value over the control channel: NOT VERIFIED, see the handoff)
        sx_e2e_client::editor::click_scrolled(&mut s.client, "fx-item-favorites-rotate_90_clockwise")?;
        wait_probe(&mut s.client, "rotated", |p| {
            num(p, "width") == 720.0 && num(p, "height") == 1280.0
        })?;
        // Undo three times restores the capture
        for _ in 0..3 {
            click_ed(&mut s.client, "tb-undo")?;
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
        wait_probe(&mut s.client, "undone", |p| num(p, "width") == 1280.0)?;
        check(first_pixel(&mut s)? == json!([0, 0, 50, 255]), || {
            "undo did not restore the pixel".into()
        })
    })();
    s.close();
    outcome.unwrap();
}

/// Covers: [F-FX-01] the browser lists the live effects of the original: 32 adjustments, 32 manipulations, 13 drawings and 153 filters
#[test]
fn the_browser_lists_the_live_effects_of_the_original_32_adjustments_32_manipulations_13_drawings_and_153_filters()
 {
    let mut s = start();
    let outcome = (|| -> Result<(), String> {
        start_capture(&mut s.client, "AnnotateImage")?;
        // Wait for the state hasPicture
        wait_probe(&mut s.client, "the capture", |p| p["hasPicture"] == true)?;
        click_ed(&mut s.client, "tb-ImageEffects")?;
        // Wait until the editor draws fx-item-adjustments-invert
        wait_id(&mut s.client, "fx-item-adjustments-invert")?;
        let shown = ids(&mut s.client);
        let count = |group: &str| {
            shown
                .iter()
                .filter(|i| i.starts_with(&format!("fx-item-{group}-")))
                .count()
        };
        let sizes = [
            count("adjustments"),
            count("manipulations"),
            count("drawings"),
            count("filters"),
        ];
        check(sizes == [32, 32, 13, 153], || format!("sizes {sizes:?}"))
    })();
    s.close();
    outcome.unwrap();
}
