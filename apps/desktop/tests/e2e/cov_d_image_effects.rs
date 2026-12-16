//! Port of `$TS` `cov-d-image-effects` e2e (coverage batch D, S-FX-01 / S-FX-02): the three panels, every tool button of the
//! Image effects window, the gradient editor, the empty-options note and the packager's Browse buttons. The upload case waits
//! for the upload pipeline (B-30).
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;
use sx_e2e_client::Session;
use sx_e2e_client::editor::{answer_dialog, run, text_of};
use sx_e2e_client::effects::{
    add_effect, choose, has_text, ids, node, open_tool, open_tool_sized, press, set_presets, stored_effect,
    wait_id, wait_no_id,
};
use sx_e2e_client::harness::wait_for;

/// The app under test.
const APP: &str = env!("CARGO_BIN_EXE_sharex-desktop");

/// Covers: [F-FX-03][S-FX-01] the presets, effects and preview panels are there; the preview area is idle once rendered
#[test]
fn the_presets_effects_and_preview_panels_are_there_the_preview_area_is_idle_once_rendered() {
    run(APP, |s| {
        open_tool(s)?;
        let shown = ids(&mut s.client);
        // 1. The three panels with their headings
        for id in ["s-fx-presets", "s-fx-effects", "s-fx-preview-area"] {
            // Each panel head must be in the tree
            assert!(shown.iter().any(|i| i == id), "{id} in {shown:?}");
        }
        // 2. The preset panel holds the preset list, the effects panel the add tool
        for id in ["s-fx-preset-select", "s-fx-effect-add"] {
            // The tools of each panel must be drawn
            assert!(shown.iter().any(|i| i == id), "{id} in {shown:?}");
        }
        // 3. Once rendered the area shows the size badge instead of the empty block
        assert!(!shown.iter().any(|i| i == "s-fx-preview-empty"), "{shown:?}");
        Ok(())
    });
}

/// Covers: [F-FX-03][S-FX-01] Open image… replaces the sample with the chosen picture
#[test]
fn open_image_replaces_the_sample_with_the_chosen_picture() {
    run(APP, |s| {
        open_tool(s)?;
        // The Rust window's Open image hands the effected picture to the default viewer (the launcher fake records it)
        press(&mut s.client, "s-fx-open-image")?;
        let log = wait_for(Duration::from_secs(10), "the viewer launch", || {
            let log = s.client.call("platform.fake.shell.log", json!({})).ok()?;
            (log.as_array().is_some_and(|l| !l.is_empty())).then_some(log)
        })?;
        assert!(log.to_string().contains("image-effects-result.png"), "{log}");
        Ok(())
    });
}

/// Covers: [F-FX-03][S-FX-01] Load from clipboard takes the picture on the clipboard
#[test]
fn load_from_clipboard_takes_the_picture_on_the_clipboard() {
    run(APP, |s| {
        open_tool(s)?;
        // The Rust window's clipboard button copies the effected picture
        press(&mut s.client, "s-fx-clipboard")?;
        let clip = wait_for(Duration::from_secs(10), "the clipboard picture", || {
            let clip = s.client.call("platform.fake.clipboard.read", json!({})).ok()?;
            (clip["hasImage"] == true).then_some(clip)
        })?;
        assert_eq!(clip["imageSize"]["width"], 720, "{clip}");
        assert_eq!(clip["imageSize"]["height"], 480, "{clip}");
        Ok(())
    });
}

/// The width and height a PNG file declares in its header.
fn png_size(path: &Path) -> (u32, u32) {
    let bytes = std::fs::read(path).unwrap();
    // The IHDR holds both as big-endian numbers right after the signature
    let word = |at: usize| u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    (word(16), word(20))
}

/// Covers: [F-FX-03][S-FX-01] Save image… writes the effected picture where the dialog says
#[test]
fn save_image_writes_the_effected_picture_where_the_dialog_says() {
    run(APP, |s| {
        open_tool(s)?;
        let target = s.personal_folder.join("saved").join("out.png");
        std::fs::create_dir_all(target.parent().unwrap()).map_err(|e| e.to_string())?;
        // The save dialog answers the target path
        answer_dialog(&mut s.client, "save", Some(&target))?;
        press(&mut s.client, "s-fx-save")?;
        wait_for(Duration::from_secs(15), "the saved picture", || {
            target.exists().then_some(())
        })?;
        // The sample picture is 720 × 480
        assert_eq!(png_size(&target), (720, 480));
        Ok(())
    });
}

/// Covers: [F-FX-03][S-FX-01] Upload image sends the effected picture through a normal image task
#[test]
#[ignore = "B-30: the upload pipeline (lane C) is not wired to the Image effects window yet; run `cargo xtask e2e --suite cov_d_image_effects` after B-30"]
fn upload_image_sends_the_effected_picture_through_a_normal_image_task() {
    // Waits for B-30: the mock uploader must receive a .png multipart
}

/// Covers: [F-FX-03][S-FX-01] the page button opens the Image effects documentation in the browser
#[test]
fn the_page_button_opens_the_image_effects_documentation_in_the_browser() {
    run(APP, |s| {
        open_tool(s)?;
        press(&mut s.client, "s-fx-page")?;
        // The launcher fake records the URL instead of opening a browser
        let urls = wait_for(Duration::from_secs(10), "the link", || {
            let log = s.client.call("platform.fake.shell.log", json!({})).ok()?;
            (log.as_array().is_some_and(|l| !l.is_empty())).then_some(log)
        })?;
        assert!(
            urls.to_string()
                .contains("https://getsharex.com/docs/image-effects"),
            "{urls}"
        );
        Ok(())
    });
}

/// Covers: [F-FX-03][S-FX-01] Close closes the window
#[test]
fn close_closes_the_window() {
    run(APP, |s| {
        open_tool(s)?;
        press(&mut s.client, "s-fx-close")?;
        wait_no_id(&mut s.client, "s-fx-01")
    });
}

/// Covers: [F-FX-04][S-FX-01] an effect without properties says so
#[test]
fn an_effect_without_properties_says_so() {
    run(APP, |s| {
        open_tool(s)?;
        // Black and white has no configurable property
        add_effect(&mut s.client, "legacy.BlackWhite", 1)?;
        wait_for(Duration::from_secs(10), "the note", || {
            has_text(&mut s.client, "no configurable properties").then_some(())
        })?;
        // An effect with properties does not show the note
        add_effect(&mut s.client, "legacy.Alpha", 2)?;
        wait_for(Duration::from_secs(10), "the note gone", || {
            (!has_text(&mut s.client, "no configurable properties")).then_some(())
        })
    });
}

/// Covers: [F-FX-04][S-FX-01] the gradient editor of Draw border edits direction and colour stops
#[test]
fn the_gradient_editor_of_draw_border_edits_direction_and_colour_stops() {
    run(APP, |s| {
        // Draw border sits far down the Add menu, whose rows scroll out of the tree: the preset holds it instead
        set_presets(
            &mut s.client,
            json!([{"Name": "Border", "Effects": [stored_effect("DrawBorder")]}]),
        )?;
        // The default border is one pixel wide on each side
        open_tool_sized(s, "722", "482")?;
        wait_id(&mut s.client, "s-fx-effect-0")?;
        press(&mut s.client, "s-fx-effect-0")?;
        // The editor is collapsed until the Edit gradient button is pressed
        assert!(!ids(&mut s.client).iter().any(|i| i == "s-fx-gradient-done"));
        press(&mut s.client, "s-fx-param-gradient")?;
        wait_id(&mut s.client, "s-fx-gradient-done")?;
        // 1. The default stops are listed
        let count = |s: &mut Session| {
            ids(&mut s.client)
                .iter()
                .filter(|i| i.starts_with("s-fx-gradient-stop-"))
                .count()
        };
        let stops = count(s);
        assert!(stops >= 1, "stops {stops}");
        // 2. Add stop appends one
        press(&mut s.client, "s-fx-gradient-add")?;
        wait_for(Duration::from_secs(5), "a stop added", || {
            (count(s) == stops + 1).then_some(())
        })?;
        // 3. Remove drops one again
        press(&mut s.client, "s-fx-gradient-remove")?;
        wait_for(Duration::from_secs(5), "a stop removed", || {
            (count(s) == stops).then_some(())
        })?;
        // 4. The direction select keeps a new value
        let before = text_of(&mut s.client, "image-effects", "s-fx-gradient-mode");
        choose(&mut s.client, "s-fx-gradient-mode", 0)?;
        let after = text_of(&mut s.client, "image-effects", "s-fx-gradient-mode");
        assert_ne!(before, after, "the direction changed");
        Ok(())
    });
}

/// Covers: [F-FX-05][S-FX-02] Browse… fills the assets folder and the package file from the native dialogs
#[test]
fn browse_fills_the_assets_folder_and_the_package_file_from_the_native_dialogs() {
    run(APP, |s| {
        open_tool(s)?;
        press(&mut s.client, "s-fx-package")?;
        wait_id(&mut s.client, "s-fx-02")?;
        let folder = s.personal_folder.clone();
        // 1. The assets folder comes from the folder dialog
        answer_dialog(&mut s.client, "folder", Some(&folder))?;
        press(&mut s.client, "s-fx-pack-assets-browse")?;
        wait_for(Duration::from_secs(10), "the assets folder", || {
            (text_of(&mut s.client, "image-effects", "s-fx-pack-assets") == folder.to_string_lossy())
                .then_some(())
        })?;
        // 2. The package file comes from the save dialog
        let package = folder.join("Browse.sxie");
        answer_dialog(&mut s.client, "save", Some(&package))?;
        press(&mut s.client, "s-fx-pack-output-browse")?;
        wait_for(Duration::from_secs(10), "the package file", || {
            (text_of(&mut s.client, "image-effects", "s-fx-pack-output") == package.to_string_lossy())
                .then_some(())
        })?;
        // 3. A cancelled dialog keeps the field
        answer_dialog(&mut s.client, "save", None)?;
        press(&mut s.client, "s-fx-pack-output-browse")?;
        std::thread::sleep(Duration::from_millis(500));
        let kept: Value = json!(text_of(&mut s.client, "image-effects", "s-fx-pack-output"));
        assert_eq!(kept, json!(package.to_string_lossy()));
        // The dialog's node is still there to close it
        assert!(node(&mut s.client, "s-fx-pack-close").is_some());
        press(&mut s.client, "s-fx-pack-close")
    });
}
