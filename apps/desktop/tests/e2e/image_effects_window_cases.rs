//! Port of `$TS` `image-effects-window` e2e (plan P4-07): the tool opens with a sample picture and a live preview, a
//! preset is built from the legacy effects, packaged to `.sxie`, imported again by dropping the package, and applied to
//! a workflow capture.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::time::Duration;
use sx_e2e_client::editor::{fill, nodes_with, run_on_screen, text_of};
use sx_e2e_client::effects::{
    add_effect_scrolled, has_text, open_tool, press, wait_id, wait_no_id, wait_preview,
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
