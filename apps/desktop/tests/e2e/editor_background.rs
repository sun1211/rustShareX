//! Port of `$TS` `editor-background` e2e (plan P4-08): the Background panel opens from the toolbar or by itself for
//! BeautifyImage, its options frame the picture and Continue returns the framed picture to the task.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::time::Duration;
use sx_e2e_client::editor::{
    check, click_ed, click_until, fill, ids, nodes_with, num, pick_background_type, probe, run_on_screen,
    set_slider, task_editor, wait_id, wait_no_id, wait_probe,
};
use sx_e2e_client::harness::{screenshot_files, wait_for};
use sx_e2e_client::pipeline::configure_pipeline;
use sx_e2e_client::session::Session;

/// The app under test.
const APP: &str = env!("CARGO_BIN_EXE_sharex-desktop");

/// The saved picture of the screenshots folder, once Continue wrote it.
fn saved_picture(s: &mut Session) -> Result<image::RgbaImage, String> {
    // Continue hands the framed picture back to the task, which saves it
    click_ed(&mut s.client, "bb-continue")?;
    let folder = s.personal_folder.clone();
    // The save runs on the task's thread: poll until the file shows
    let files = wait_for(Duration::from_secs(20), "the saved file", || {
        Some(screenshot_files(&folder)).filter(|f| !f.is_empty())
    })?;
    Ok(image::open(&files[0]).map_err(|e| e.to_string())?.to_rgba8())
}

/// Covers: [S-ED-01][F-PIPE-06][F-BEA-01] opens from the toolbar; Continue returns the picture framed by a red margin
#[test]
fn opens_from_the_toolbar_continue_returns_the_picture_framed_by_a_red_margin() {
    run_on_screen(APP, "single", |s| {
        configure_pipeline(&mut s.client, &s.personal_folder, &serde_json::json!({}))?;
        let state = task_editor(s, "AnnotateImage, SaveImageToFile")?;
        let (w, h) = (num(&state, "width") as u32, num(&state, "height") as u32);
        // 1. The toolbar toggle opens the panel
        check(!ids(&mut s.client).iter().any(|i| i == "bg-margin"), || {
            "the panel is open already".into()
        })?;
        click_ed(&mut s.client, "tb-Background")?;
        wait_id(&mut s.client, "bg-margin")?;
        // 2. A red Color background with a 30 px margin and no rounding or shadow
        set_slider(&mut s.client, "bg-margin", (0.0, 400.0), 30.0)?;
        set_slider(&mut s.client, "bg-padding", (0.0, 400.0), 0.0)?;
        set_slider(&mut s.client, "bg-roundedCorner", (0.0, 200.0), 0.0)?;
        set_slider(&mut s.client, "bg-shadowRadius", (0.0, 200.0), 0.0)?;
        // Smart padding off so no uniform border is trimmed
        click_until(&mut s.client, "bg-smartPadding", |p| {
            p["background"]["smartPadding"] == false
        })?;
        pick_background_type(&mut s.client, "Color")?;
        wait_probe(&mut s.client, "type Color", |p| {
            p["background"]["type"] == "Color"
        })?;
        wait_id(&mut s.client, "bg-color")?;
        fill(&mut s.client, "editor", "bg-color", "#FFFF0000")?;
        wait_probe(&mut s.client, "the options", |p| {
            p["background"]["color"] == "#FFFF0000"
                && p["background"]["margin"] == 30.0
                && p["background"]["smartPadding"] == false
        })?;
        // 3. Continue exports the framed picture: the size grew by the margin and the corner is red
        let img = saved_picture(s)?;
        check((img.width(), img.height()) == (w + 60, h + 60), || {
            format!("saved {}x{}", img.width(), img.height())
        })?;
        check(img.get_pixel(0, 0).0[..3] == [255, 0, 0], || {
            format!("corner {:?}", img.get_pixel(0, 0))
        })
    });
}

/// Covers: [S-ED-01][F-PIPE-06][F-BEA-01][FS-14-03][FS-14-09] opens the panel by itself; every type, slider, smart padding and ratio drives core; Continue saves the framed picture
#[test]
fn opens_the_panel_by_itself_every_type_slider_smart_padding_and_ratio_drives_core_continue_saves_the_framed_picture()
 {
    run_on_screen(APP, "single", |s| {
        configure_pipeline(&mut s.client, &s.personal_folder, &serde_json::json!({}))?;
        let state = task_editor(s, "BeautifyImage, SaveImageToFile")?;
        let (w, h) = (num(&state, "width") as u32, num(&state, "height") as u32);
        // 1. BeautifyImage opens the editor with the Background panel already open (no toolbar click)
        wait_id(&mut s.client, "bg-margin")?;
        // 2. The type list is the original's; the wallpaper is offered where the host can read it
        click_ed(&mut s.client, "bg-type")?;
        let labels = {
            let mut found: Vec<String> = Vec::new();
            wait_for(Duration::from_secs(10), "the type rows", || {
                found = nodes_with(&mut s.client, "editor", "bg-type-opt-")
                    .iter()
                    .filter_map(|r| r["label"].as_str().map(str::to_owned))
                    .collect();
                (found.len() >= 4).then_some(())
            })?;
            found
        };
        // The original's four types are all offered (the wallpaper follows where the host can read it)
        check(
            ["Gradient", "Color", "Transparent", "Image"]
                .iter()
                .all(|t| labels.iter().any(|l| l == t)),
            || format!("types {labels:?}"),
        )?;
        // 3. Each type shows its own fill controls
        pick_background_type(&mut s.client, "Gradient")?;
        wait_id(&mut s.client, "bg-gradient")?;
        wait_id(&mut s.client, "bg-gradient2")?;
        let presets = ids(&mut s.client)
            .iter()
            .filter(|i| i.starts_with("bg-preset-"))
            .count();
        check(presets > 0, || "no gradient presets".into())?;
        // A preset sets both stops, kept as #AARRGGBB
        click_ed(&mut s.client, "bg-preset-1")?;
        wait_probe(&mut s.client, "preset 1", |p| {
            p["background"]["type"] == "Gradient"
                && p["background"]["gradient1"] == "#FF2193B0"
                && p["background"]["gradient2"] == "#FF6DD5ED"
        })?;
        pick_background_type(&mut s.client, "Color")?;
        wait_id(&mut s.client, "bg-color")?;
        wait_no_id(&mut s.client, "bg-gradient")?;
        pick_background_type(&mut s.client, "Image")?;
        wait_id(&mut s.client, "bg-browse")?;
        pick_background_type(&mut s.client, "Transparent")?;
        // Transparent has no fill controls at all
        wait_no_id(&mut s.client, "bg-color")?;
        wait_no_id(&mut s.client, "bg-browse")?;
        // 4. Every slider writes its option
        for (key, id, max, value) in [
            ("margin", "bg-margin", 400.0, 20.0),
            ("padding", "bg-padding", 400.0, 7.0),
            ("roundedCorner", "bg-roundedCorner", 200.0, 9.0),
            ("shadowRadius", "bg-shadowRadius", 200.0, 11.0),
        ] {
            set_slider(&mut s.client, id, (0.0, max), value)?;
            wait_probe(&mut s.client, key, |p| p["background"][key] == value)?;
        }
        // 5. Smart padding flips on each click
        let smart = probe(&mut s.client)?["background"]["smartPadding"] == true;
        // The first click flips it, the second restores it
        click_ed(&mut s.client, "bg-smartPadding")?;
        wait_probe(&mut s.client, "smart padding toggled", |p| {
            p["background"]["smartPadding"] == !smart
        })?;
        // Smart padding off for the export so the size check is exact (it trims uniform borders)
        if !smart {
            click_ed(&mut s.client, "bg-smartPadding")?;
        }
        wait_probe(&mut s.client, "smart padding off", |p| {
            p["background"]["smartPadding"] == false
        })?;
        // 6. Every output ratio button selects its ratio
        for ratio in ["Auto", "1:1", "4:3", "16:9", "3:2", "2:1", "9:16", "3:4", "2:3"] {
            let id = format!("bg-ratio-{ratio}");
            // A ratio the panel does not list is skipped by the id check below
            if ids(&mut s.client).contains(&id) {
                click_ed(&mut s.client, &id)?;
                wait_probe(&mut s.client, ratio, |p| p["background"]["ratio"] == ratio)?;
            }
        }
        // 7. Export: a transparent 20 px margin, nothing else, square output
        for (id, max) in [
            ("bg-padding", 400.0),
            ("bg-roundedCorner", 200.0),
            ("bg-shadowRadius", 200.0),
        ] {
            set_slider(&mut s.client, id, (0.0, max), 0.0)?;
        }
        click_ed(&mut s.client, "bg-ratio-1:1")?;
        wait_probe(&mut s.client, "1:1", |p| p["background"]["ratio"] == "1:1")?;
        let img = saved_picture(s)?;
        // 1:1 pads the framed picture to a square at least as large as picture + 2 x margin
        check(img.width() == img.height(), || {
            format!("not square: {}x{}", img.width(), img.height())
        })?;
        check(img.width() >= w.max(h) + 40, || {
            format!("too small: {}", img.width())
        })?;
        // The transparent margin leaves the corner fully transparent
        check(img.get_pixel(0, 0).0[3] == 0, || {
            format!("corner {:?}", img.get_pixel(0, 0))
        })
    });
}
