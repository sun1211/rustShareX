//! Port of `$TS` `image-effects-window` e2e (plan P4-07): the tool opens with a sample picture and a live preview, a
//! preset is built from the legacy effects, packaged to `.sxie`, imported again by dropping the package, and applied to
//! a workflow capture.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::time::Duration;
use sx_e2e_client::editor::{fill, nodes_with, run_on_screen, text_of};
use sx_e2e_client::effects::{
    add_effect_scrolled, has_text, open_tool, press, set_presets, wait_id, wait_no_id, wait_preview,
};
use sx_e2e_client::harness::{screenshot_files, wait_for};
use sx_e2e_client::pipeline::{configure_pipeline, start_capture};

/// The app under test.
const APP: &str = env!("CARGO_BIN_EXE_sharex-desktop");

/// How many presets the window lists.
fn preset_count(client: &mut sx_e2e_client::client::Client) -> usize {
    nodes_with(client, "image-effects", "s-fx-preset-")
        .iter()
        .filter(|n| {
            // Only the numbered rows are presets; the tools share the prefix
            n["id"]
                .as_str()
                .and_then(|i| i.rsplit('-').next())
                .is_some_and(|t| t.parse::<usize>().is_ok())
        })
        .count()
}

/// Covers: [F-PIPE-07][F-FX-03][F-FX-04][F-FX-05][S-FX-01][S-FX-02] builds a preset, previews it, packages it to .sxie, imports it by drop, and applies it to a capture
#[test]
fn builds_a_preset_previews_it_packages_it_to_sxie_imports_it_by_drop_and_applies_it_to_a_capture() {
    run_on_screen(APP, "single", |s| {
        configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
        // 1. The sample picture (720 x 480) is previewed
        open_tool(s)?;
        let before = preset_count(&mut s.client);
        // 2. Name the preset, add Canvas from Manipulations and give it a 30 px bottom margin
        fill(&mut s.client, "image-effects", "s-fx-preset-name", "E2E")?;
        add_effect_scrolled(&mut s.client, "legacy.Canvas", 1)?;
        press(&mut s.client, "s-fx-effect-0")?;
        wait_id(&mut s.client, "s-fx-param-margin-b")?;
        // The spinner raises the bottom margin one pixel per click (typing into this field is lost after the Add menu scroll: see the handoff)
        for _ in 0..30 {
            press(&mut s.client, "s-fx-param-margin-b-up")?;
        }
        wait_preview(&mut s.client, "720", "510")?;
        // 3. Package it (no assets): Create package writes the file and says so
        press(&mut s.client, "s-fx-package")?;
        wait_id(&mut s.client, "s-fx-02")?;
        let package = s.personal_folder.join("E2E.sxie");
        fill(
            &mut s.client,
            "image-effects",
            "s-fx-pack-output",
            &package.to_string_lossy(),
        )?;
        fill(&mut s.client, "image-effects", "s-fx-pack-assets", "")?;
        press(&mut s.client, "s-fx-pack-create")?;
        wait_for(Duration::from_secs(15), "the package", || {
            has_text(&mut s.client, "Package created successfully.").then_some(())
        })?;
        assert!(package.exists(), "the package file");
        press(&mut s.client, "s-fx-pack-close")?;
        wait_no_id(&mut s.client, "s-fx-02")?;
        // 4. Drop the package on the window: a second preset appears and is selected
        s.client.call(
            "ui.dropFiles",
            json!({ "paths": [package.to_string_lossy()], "viewport": "image-effects" }),
        )?;
        wait_for(Duration::from_secs(15), "the imported preset", || {
            (preset_count(&mut s.client) == before + 1).then_some(())
        })?;
        wait_for(Duration::from_secs(10), "the imported name", || {
            (text_of(&mut s.client, "image-effects", "s-fx-preset-name") == "E2E").then_some(())
        })?;
        // 5. Select the first preset again so the capture uses the edited one
        press(&mut s.client, &format!("s-fx-preset-{}", before - 1))?;
        wait_for(Duration::from_secs(10), "the edited preset", || {
            (text_of(&mut s.client, "image-effects", "s-fx-preset-name") == "E2E").then_some(())
        })?;
        // 6. A capture runs the selected preset: 320 x 200 grows to 320 x 230
        start_capture(&mut s.client, "AddImageEffects, SaveImageToFile")?;
        let folder = s.personal_folder.clone();
        let files = wait_for(Duration::from_secs(30), "the captured file", || {
            Some(screenshot_files(&folder)).filter(|f| !f.is_empty())
        })?;
        let img = image::open(&files[0]).map_err(|e| e.to_string())?;
        assert_eq!((img.width(), img.height()), (320, 230), "the capture size");
        Ok(())
    });
}

/// Covers: [F-PIPE-07][F-FX-03] FR-01: a preset list written to the settings while the app runs is the one the next capture
/// applies (the effects hook reads the document again when its revision moves). A fresh install's default preset grows a
/// 320 x 200 capture to 320 x 230; a stored preset without effects must leave it at 320 x 200.
#[test]
fn a_preset_stored_while_the_app_runs_is_the_one_the_next_capture_applies() {
    run_on_screen(APP, "single", |s| {
        configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
        // The list the settings hold now: one preset that does nothing, selected
        set_presets(&mut s.client, json!([{ "Name": "plain", "Effects": [] }]))?;
        sx_e2e_client::editor::set_setting(
            &mut s.client,
            "DefaultTaskSettings.ImageSettings.SelectedImageEffectPreset",
            json!(0),
        )?;
        // A capture through the AddImageEffects step
        start_capture(&mut s.client, "AddImageEffects, SaveImageToFile")?;
        let folder = s.personal_folder.clone();
        let files = wait_for(Duration::from_secs(30), "the captured file", || {
            Some(screenshot_files(&folder)).filter(|f| !f.is_empty())
        })?;
        let img = image::open(&files[0]).map_err(|e| e.to_string())?;
        // The picture is as captured: the stored preset ran, the default one did not
        assert_eq!((img.width(), img.height()), (320, 200), "the capture size");
        Ok(())
    });
}

/// A stored preset that grows the picture by `bottom` rows, as the document spells the Canvas effect.
fn grow(name: &str, bottom: u32) -> Value {
    json!({ "Name": name, "Effects": [{
        "$type": "ShareX.ImageEffectsLib.Canvas, ShareX.ImageEffectsLib",
        "Margin": format!("0, 0, 0, {bottom}"),
    }] })
}

/// Stores the presets and the effects switches (`ImageSettings` of the default task settings), then takes one capture through the
/// AddImageEffects step without waiting for it.
fn start_effects_capture(
    s: &mut sx_e2e_client::session::Session,
    presets: Value,
    selected: i64,
    random: bool,
    window: bool,
) -> Result<(), String> {
    set_presets(&mut s.client, presets)?;
    // The switches and the selection, each through the settings command like the Image page
    for (member, value) in [
        ("SelectedImageEffectPreset", json!(selected)),
        ("UseRandomImageEffect", json!(random)),
        ("ShowImageEffectsWindowAfterCapture", json!(window)),
    ] {
        sx_e2e_client::editor::set_setting(
            &mut s.client,
            &format!("DefaultTaskSettings.ImageSettings.{member}"),
            value,
        )?;
    }
    start_capture(&mut s.client, "AddImageEffects, SaveImageToFile")
}

/// The size of the one picture the capture saved, once the task is done.
fn saved_size(s: &mut sx_e2e_client::session::Session) -> Result<(u32, u32), String> {
    let folder = s.personal_folder.clone();
    // The file appears when the task reaches its save step
    let files = wait_for(Duration::from_secs(30), "the captured file", || {
        Some(screenshot_files(&folder)).filter(|f| !f.is_empty())
    })?;
    let img = image::open(&files[0]).map_err(|e| e.to_string())?;
    Ok((img.width(), img.height()))
}

/// Covers: [F-PIPE-07][F-FX-03][S-FX-01] FR-22: with "Show image effects window after capture" the capture waits for the window;
/// picking another preset and Continue applies that one (320 x 230) and the choice is saved as the selected preset.
#[test]
fn the_effects_chooser_opens_after_capture_and_applies_the_picked_preset() {
    run_on_screen(APP, "single", |s| {
        configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
        // Preset 0 leaves the picture, preset 1 grows it by 30 rows; 0 is selected
        start_effects_capture(
            s,
            json!([{ "Name": "plain", "Effects": [] }, grow("grow", 30)]),
            0,
            false,
            true,
        )?;
        // The task waits at the window: nothing is saved yet
        sx_e2e_client::pipeline::wait_for_dialog(
            &mut s.client,
            "image-effects-choice",
            "s-pipe-effects-continue",
        )?;
        assert!(
            screenshot_files(&s.personal_folder).is_empty(),
            "saved before the answer"
        );
        // Pick the second preset and continue
        s.client.call(
            "ui.clickId",
            json!({ "viewport": "image-effects-choice", "id": "s-pipe-effects-item-1" }),
        )?;
        s.client.call(
            "ui.clickId",
            json!({ "viewport": "image-effects-choice", "id": "s-pipe-effects-continue" }),
        )?;
        assert_eq!(saved_size(s)?, (320, 230), "the picked preset was not applied");
        // The choice is kept as the selected preset
        wait_for(Duration::from_secs(10), "the selected preset saved", || {
            let config = sx_e2e_client::harness::read_application_config(&s.personal_folder)
                .ok()
                .flatten()?;
            (config.pointer("/DefaultTaskSettings/ImageSettings/SelectedImageEffectPreset")? == &json!(1))
                .then_some(())
        })?;
        Ok(())
    });
}

/// Covers: [F-PIPE-07][F-FX-03][S-FX-01] FR-22 (`$TS` `chooseImageEffects`): Cancel in the window keeps the preset it opened on and
/// the capture goes on, it does not stop the task.
#[test]
fn cancel_in_the_effects_chooser_keeps_the_selected_preset_and_the_capture_goes_on() {
    run_on_screen(APP, "single", |s| {
        configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
        // The grow preset is selected from the start
        start_effects_capture(
            s,
            json!([{ "Name": "plain", "Effects": [] }, grow("grow", 30)]),
            1,
            false,
            true,
        )?;
        sx_e2e_client::pipeline::wait_for_dialog(
            &mut s.client,
            "image-effects-choice",
            "s-pipe-effects-cancel",
        )?;
        // The user moves to the first preset, then cancels: the opening selection still applies
        s.client.call(
            "ui.clickId",
            json!({ "viewport": "image-effects-choice", "id": "s-pipe-effects-item-0" }),
        )?;
        s.client.call(
            "ui.clickId",
            json!({ "viewport": "image-effects-choice", "id": "s-pipe-effects-cancel" }),
        )?;
        assert_eq!(
            saved_size(s)?,
            (320, 230),
            "Cancel stopped the capture or lost the selection"
        );
        Ok(())
    });
}

/// Covers: [F-PIPE-07][F-FX-03] FR-22: "Use random image effect" applies one of the presets whatever is selected, and without it an
/// index that names no preset leaves the picture as captured.
#[test]
fn use_random_image_effect_applies_one_of_the_presets_and_without_it_an_invalid_index_applies_none() {
    run_on_screen(APP, "single", |s| {
        configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
        // Two presets that grow the picture by different amounts; the selection names none of them
        let presets = json!([grow("small", 30), grow("large", 60)]);
        // 1. Random off: index 9 names no preset, the picture stays 320 x 200
        start_effects_capture(s, presets.clone(), 9, false, false)?;
        assert_eq!(
            saved_size(s)?,
            (320, 200),
            "an index past the list applied a preset"
        );
        // 2. Random on: one of the two applies, so the picture grows
        for file in screenshot_files(&s.personal_folder) {
            std::fs::remove_file(file).map_err(|e| e.to_string())?;
        }
        start_effects_capture(s, presets, 9, true, false)?;
        let (width, height) = saved_size(s)?;
        assert!(
            width == 320 && [230, 260].contains(&height),
            "random gave {width} x {height}"
        );
        Ok(())
    });
}
