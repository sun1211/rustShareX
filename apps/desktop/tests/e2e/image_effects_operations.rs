//! `$TS` `image-effects-operations` e2e cases (R6-07 / B-28): the Add menu and effect commands, the preset list, the packager checks, malicious packages and the legacy round trip.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::time::Duration;
use sx_e2e_client::Session;
use sx_e2e_client::editor::{fill, nodes_with, run, text_of};
use sx_e2e_client::effects::{
    add_effect_scrolled, has_text, ids, open_tool, press, wait_id, wait_no_id, wait_preview,
};
use sx_e2e_client::harness::{read_application_config, wait_for};
use sx_effects::{EffectCategory, effect_catalog, import_preset_package, legacy_type_of};

/// The app under test.
const APP: &str = env!("CARGO_BIN_EXE_sharex-desktop");

/// The legacy effects of a category in catalog order: (id, name).
fn legacy_of(category: EffectCategory) -> Vec<(String, String)> {
    effect_catalog()
        .by_category(category)
        .iter()
        // Only the 51 effects of the original can be stored in a preset
        .filter(|e| e.id().starts_with("legacy."))
        .map(|e| (e.id().to_owned(), e.name().to_owned()))
        .collect()
}

/// The names shown in the effect list, in order (each row is `s-fx-effect-<n>`).
fn effect_names(s: &mut Session) -> Vec<String> {
    let mut rows: Vec<(usize, String)> = nodes_with(&mut s.client, "image-effects", "s-fx-effect-")
        .into_iter()
        .filter_map(|n| {
            // Only the numbered rows are effects; the command buttons share the prefix
            let index = n["id"]
                .as_str()?
                .strip_prefix("s-fx-effect-")?
                .parse::<usize>()
                .ok()?;
            Some((index, n["label"].as_str().unwrap_or_default().to_owned()))
        })
        .collect();
    rows.sort();
    rows.into_iter().map(|(_, name)| name).collect()
}

/// Waits until the effect list shows exactly `expected`.
fn wait_effects(s: &mut Session, expected: &[&str]) -> Result<(), String> {
    wait_for(Duration::from_secs(10), "the effect list", || {
        (effect_names(s) == expected).then_some(())
    })
    .map_err(|e| format!("{e}; the list is {:?}", effect_names(s)))
}

/// Covers: [F-FX-03][F-FX-04][S-FX-01][S-FX-03][FS-14-10] the Add menu lists the 51 legacy effects by category; every effect command, Delete, refresh/F5 and Clear with No / Yes
#[test]
fn the_add_menu_lists_the_51_legacy_effects_by_category_every_effect_command_delete_refresh_f5_and_clear_with_no_yes()
 {
    run(APP, |s| {
        open_tool(s)?;
        // 1. The menu lists exactly the 51 legacy effects of the four categories, each with its catalog name
        let mut expected: Vec<(String, String)> = [
            EffectCategory::Adjustments,
            EffectCategory::Manipulations,
            EffectCategory::Drawings,
            EffectCategory::Filters,
        ]
        .into_iter()
        .flat_map(legacy_of)
        .map(|(id, name)| (format!("s-fx-add-{}", id.replace('.', "").to_lowercase()), name))
        .collect();
        assert_eq!(expected.len(), 51, "the original has 51 effects");
        press(&mut s.client, "s-fx-effect-add")?;
        wait_id(&mut s.client, "s-fx-add-legacycanvas")?;
        let mut listed: Vec<(String, String)> = nodes_with(&mut s.client, "image-effects", "s-fx-add-")
            .into_iter()
            .map(|n| {
                (
                    n["id"].as_str().unwrap_or_default().to_owned(),
                    n["label"].as_str().unwrap_or_default().to_owned(),
                )
            })
            .collect();
        listed.sort();
        expected.sort();
        assert_eq!(listed, expected, "the Add menu rows");
        // A second click on Add closes the menu
        press(&mut s.client, "s-fx-effect-add")?;
        wait_no_id(&mut s.client, "s-fx-add-legacycanvas")?;
        // 2. Two effects: the first adjustment and Canvas; a new effect goes after the selected one and is selected
        let first = legacy_of(EffectCategory::Adjustments).remove(0);
        let first_name = first.1.as_str();
        add_effect_scrolled(&mut s.client, &first.0, 1)?;
        add_effect_scrolled(&mut s.client, "legacy.Canvas", 2)?;
        wait_effects(s, &[first_name, "Canvas"])?;
        // 3. Duplicate: a copy of the selected Canvas after it
        press(&mut s.client, "s-fx-effect-duplicate")?;
        wait_effects(s, &[first_name, "Canvas", "Canvas"])?;
        // Move the first down and back up
        press(&mut s.client, "s-fx-effect-0")?;
        press(&mut s.client, "s-fx-effect-down")?;
        wait_effects(s, &["Canvas", first_name, "Canvas"])?;
        press(&mut s.client, "s-fx-effect-up")?;
        wait_effects(s, &[first_name, "Canvas", "Canvas"])?;
        // 4. The Enabled box turns one effect off
        press(&mut s.client, "s-fx-effect-enabled-1")?;
        wait_for(Duration::from_secs(10), "the box unchecked", || {
            let boxes = nodes_with(&mut s.client, "image-effects", "s-fx-effect-enabled-1");
            (boxes.first().map(|n| n["toggled"].clone()) == Some(json!("False"))).then_some(())
        })?;
        // 5. Delete removes the selected effect, Remove too
        press(&mut s.client, "s-fx-effect-2")?;
        s.client.call(
            "ui.key",
            json!({ "key": "Delete", "modifiers": [], "viewport": "image-effects" }),
        )?;
        wait_effects(s, &[first_name, "Canvas"])?;
        press(&mut s.client, "s-fx-effect-1")?;
        press(&mut s.client, "s-fx-effect-remove")?;
        wait_effects(s, &[first_name])?;
        // 6. F5 renders the preview again: the badge stays on the picture's size
        press(&mut s.client, "s-fx-effect-0")?;
        s.client.call(
            "ui.key",
            json!({ "key": "F5", "modifiers": [], "viewport": "image-effects" }),
        )?;
        wait_preview(&mut s.client, "720", "480")?;
        // 7. S-FX-03: Clear asks first; No keeps the effects
        press(&mut s.client, "s-fx-effect-clear")?;
        wait_id(&mut s.client, "s-fx-03")?;
        assert!(
            has_text(&mut s.client, "Clear all effects from the selected preset?"),
            "the question"
        );
        press(&mut s.client, "s-fx-confirm-no")?;
        wait_no_id(&mut s.client, "s-fx-03")?;
        wait_effects(s, &[first_name])?;
        // 8. Yes empties the preset; with no effect the commands that need one are disabled
        press(&mut s.client, "s-fx-effect-clear")?;
        press(&mut s.client, "s-fx-confirm-yes")?;
        wait_effects(s, &[])?;
        // With no effect left the commands that act on one are disabled
        for id in [
            "s-fx-effect-remove",
            "s-fx-effect-duplicate",
            "s-fx-effect-up",
            "s-fx-effect-down",
            "s-fx-effect-clear",
        ] {
            // A disabled button reports `enabled: false`
            let nodes = nodes_with(&mut s.client, "image-effects", id);
            assert_eq!(
                nodes.first().map(|n| n["enabled"].clone()),
                Some(json!(false)),
                "{id} is disabled"
            );
        }
        Ok(())
    });
}

/// The names the preset list box offers, in order (empty while it cannot be read, so a wait keeps polling).
fn preset_names(s: &mut Session) -> Vec<String> {
    sx_e2e_client::effects::preset_names(&mut s.client).unwrap_or_default()
}

/// The presets the settings file holds.
fn stored_presets(s: &Session) -> Vec<Value> {
    read_application_config(&s.personal_folder)
        .ok()
        .flatten()
        .and_then(|c| {
            c.pointer("/DefaultTaskSettings/ImageSettings/ImageEffectPresets")
                .and_then(Value::as_array)
                .cloned()
        })
        .unwrap_or_default()
}

/// Covers: [F-FX-03][F-FX-04][S-FX-01][S-FX-03][FS-14-10] New, rename, Duplicate, Move up / down and Remove preset; the list is saved to the settings
#[test]
fn new_rename_duplicate_move_up_down_and_remove_preset_the_list_is_saved_to_the_settings() {
    run(APP, |s| {
        open_tool(s)?;
        let start = preset_names(s).len();
        // 1. New preset: appended, selected, unnamed until it gets a name
        press(&mut s.client, "s-fx-preset-add")?;
        wait_for(Duration::from_secs(10), "a new preset", || {
            (preset_names(s).len() == start + 1).then_some(())
        })?;
        fill(&mut s.client, "image-effects", "s-fx-preset-name", "P1")?;
        wait_for(Duration::from_secs(10), "the new name", || {
            (preset_names(s).last().map(String::as_str) == Some("P1")).then_some(())
        })?;
        // 2. Duplicate: a copy at the end with the same name
        press(&mut s.client, "s-fx-preset-duplicate")?;
        wait_for(Duration::from_secs(10), "the copy", || {
            (preset_names(s).len() == start + 2).then_some(())
        })?;
        fill(&mut s.client, "image-effects", "s-fx-preset-name", "P2")?;
        let mut tail = vec!["P1", "P2"];
        wait_for(Duration::from_secs(10), "P1 and P2", || {
            let names = preset_names(s);
            (names[start..] == tail).then_some(())
        })?;
        // 3. Move up: the selected copy goes before P1; Move down puts it back
        press(&mut s.client, "s-fx-preset-up")?;
        tail = vec!["P2", "P1"];
        wait_for(Duration::from_secs(10), "P2 first", || {
            (preset_names(s)[start..] == tail).then_some(())
        })?;
        press(&mut s.client, "s-fx-preset-down")?;
        tail = vec!["P1", "P2"];
        wait_for(Duration::from_secs(10), "P2 last", || {
            (preset_names(s)[start..] == tail).then_some(())
        })?;
        // 4. Choosing a preset from the list selects it: its row is the selected one
        sx_e2e_client::effects::select_preset(&mut s.client, start)?;
        wait_for(Duration::from_secs(10), "P1 selected", || {
            (text_of(&mut s.client, "image-effects", "s-fx-preset-name") == "P1").then_some(())
        })?;
        // 5. Remove deletes the selected preset
        press(&mut s.client, "s-fx-preset-remove")?;
        wait_for(Duration::from_secs(10), "P1 removed", || {
            let names = preset_names(s);
            (names.len() == start + 1 && !names.iter().any(|n| n == "P1")).then_some(())
        })?;
        // 6. Every change is written to the settings
        wait_for(Duration::from_secs(10), "the presets saved", || {
            (stored_presets(s).len() == start + 1).then_some(())
        })
    });
}

/// Covers: [F-FX-05][S-FX-02] asks for a name first; refuses an empty path and assets outside the effects folder; never overwrites silently; opens the folder
#[test]
fn asks_for_a_name_first_refuses_an_empty_path_and_assets_outside_the_effects_folder_never_overwrites_silently_opens_the_folder()
 {
    run(APP, |s| {
        open_tool(s)?;
        let say = |s: &mut Session, text: &str| {
            wait_for(Duration::from_secs(10), text, || {
                has_text(&mut s.client, text).then_some(())
            })
        };
        // 1. A preset without a name cannot be packaged: the dialog says so
        press(&mut s.client, "s-fx-preset-add")?;
        press(&mut s.client, "s-fx-package")?;
        wait_id(&mut s.client, "s-fx-02")?;
        say(s, "Enter a preset name before creating a package.")?;
        press(&mut s.client, "s-fx-pack-close")?;
        wait_no_id(&mut s.client, "s-fx-02")?;
        // 2. Named, the packager opens with the effects folder defaults
        fill(&mut s.client, "image-effects", "s-fx-preset-name", "Pack")?;
        press(&mut s.client, "s-fx-package")?;
        wait_id(&mut s.client, "s-fx-02")?;
        let effects = s.personal_folder.join("ImageEffects");
        wait_for(Duration::from_secs(10), "the default file", || {
            (text_of(&mut s.client, "image-effects", "s-fx-pack-output")
                == effects.join("Pack.sxie").to_string_lossy())
            .then_some(())
        })?;
        assert_eq!(
            text_of(&mut s.client, "image-effects", "s-fx-pack-assets"),
            effects.join("Pack").to_string_lossy()
        );
        // 3. Assets outside the effects folder are refused
        fill(
            &mut s.client,
            "image-effects",
            "s-fx-pack-assets",
            &s.personal_folder.to_string_lossy(),
        )?;
        press(&mut s.client, "s-fx-pack-create")?;
        say(
            s,
            "The assets folder must be inside the ShareX image effects folder.",
        )?;
        // 4. No package path
        fill(&mut s.client, "image-effects", "s-fx-pack-assets", "")?;
        fill(&mut s.client, "image-effects", "s-fx-pack-output", "")?;
        press(&mut s.client, "s-fx-pack-create")?;
        say(s, "Choose a package file path.")?;
        // 5. Created, then refused while Overwrite is off, then replaced with it on
        let target = s.personal_folder.join("Pack.sxie");
        fill(
            &mut s.client,
            "image-effects",
            "s-fx-pack-output",
            &target.to_string_lossy(),
        )?;
        press(&mut s.client, "s-fx-pack-create")?;
        say(s, "Package created successfully.")?;
        assert!(target.exists(), "the package file");
        press(&mut s.client, "s-fx-pack-create")?;
        say(
            s,
            "A package already exists at this path. Enable overwrite to replace it.",
        )?;
        press(&mut s.client, "s-fx-pack-overwrite")?;
        press(&mut s.client, "s-fx-pack-create")?;
        say(s, "Package created successfully.")?;
        // 6. Open folder hands the folder to the OS (the launcher fake records it)
        press(&mut s.client, "s-fx-pack-open-folder")?;
        let log = wait_for(Duration::from_secs(10), "the folder launch", || {
            let log = s.client.call("platform.fake.shell.log", json!({})).ok()?;
            (log.as_array().is_some_and(|l| !l.is_empty())).then_some(log)
        })?;
        assert!(
            log.to_string().contains(&*s.personal_folder.to_string_lossy()),
            "{log}"
        );
        // 7. Close shuts the dialog
        press(&mut s.client, "s-fx-pack-close")?;
        wait_no_id(&mut s.client, "s-fx-02")
    });
}

/// Writes a `.sxie` package: a zip of `entries` (name, bytes).
fn write_package(path: &std::path::Path, entries: &[(&str, Vec<u8>)]) -> Result<(), String> {
    use std::io::Write;
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipWriter::new(file);
    let options =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    // One entry per file, written under the exact name (even a hostile one)
    for (name, data) in entries {
        zip.start_file(*name, options).map_err(|e| e.to_string())?;
        zip.write_all(data).map_err(|e| e.to_string())?;
    }
    zip.finish().map_err(|e| e.to_string())?;
    Ok(())
}

/// Drops the package at `path` on the window.
fn drop_package(s: &mut Session, path: &std::path::Path) -> Result<(), String> {
    s.client
        .call(
            "ui.dropFiles",
            json!({ "paths": [path.to_string_lossy()], "viewport": "image-effects" }),
        )
        .map(|_| ())
}

/// Covers: [F-FX-06][FS-14-10] rejects each with the reason; no preset is added and nothing is written
#[test]
fn rejects_each_with_the_reason_no_preset_is_added_and_nothing_is_written() {
    run(APP, |s| {
        open_tool(s)?;
        let start = preset_names(s).len();
        let config = br#"{"Name":"Evil","Effects":[{"$type":"ShareX.ImageEffectsLib.Grayscale, ShareX.ImageEffectsLib"}]}"#.to_vec();
        let png = vec![137, 80, 78, 71];
        // Each package carries a valid Config.json plus one bad entry
        let cases: [(&str, &str, Vec<u8>, &str); 4] = [
            ("a ../ path", "../evil.png", png.clone(), "unsafe-path"),
            (
                "an absolute path",
                "/evil-absolute.png",
                png.clone(),
                "unsafe-path",
            ),
            (
                "more than 100 MB unpacked",
                "big.png",
                vec![0; 100_000_001],
                "too-large",
            ),
            ("a file that is not an image", "evil.exe", png, "non-image-asset"),
        ];
        // Each bad package in turn
        for (label, entry, data, code) in cases {
            let package = s.personal_folder.join(format!("{code}.sxie"));
            write_package(&package, &[("Config.json", config.clone()), (entry, data)])?;
            drop_package(s, &package)?;
            let reason = format!("The package is not valid ({code}).");
            wait_for(Duration::from_secs(15), label, || {
                has_text(&mut s.client, &reason).then_some(())
            })?;
            assert_eq!(preset_names(s).len(), start, "{label}: no preset was added");
        }
        // Nothing landed next to or above the effects folder
        let parent = s.personal_folder.parent().map(std::path::Path::to_path_buf);
        // Each place a rejected package could have leaked into
        for folder in [
            Some(s.personal_folder.join("ImageEffects")),
            Some(s.personal_folder.clone()),
            parent,
        ]
        .into_iter()
        .flatten()
        {
            assert!(!folder.join("evil.png").exists(), "evil.png in {folder:?}");
            assert!(!folder.join("evil.exe").exists(), "evil.exe in {folder:?}");
        }
        assert!(
            !std::path::Path::new("/evil-absolute.png").exists(),
            "the absolute entry"
        );
        Ok(())
    });
}

/// Covers: [F-FX-02][F-FX-06][FS-14-11] a package with every legacy effect imports, previews and packages back with the same effects
#[test]
fn a_package_with_every_legacy_effect_imports_previews_and_packages_back_with_the_same_effects() {
    run(APP, |s| {
        open_tool(s)?;
        // 1. Fixture: all 51 legacy classes, assembly-qualified as the original writes them
        let legacy: Vec<String> = [
            EffectCategory::Adjustments,
            EffectCategory::Manipulations,
            EffectCategory::Drawings,
            EffectCategory::Filters,
        ]
        .into_iter()
        .flat_map(legacy_of)
        .map(|(id, _)| id)
        .collect();
        let effects: Vec<Value> = legacy
            .iter()
            .enumerate()
            .map(|(index, id)| {
                let type_name = legacy_type_of(id).unwrap_or_default();
                let mut effect =
                    json!({ "$type": format!("ShareX.ImageEffectsLib.{type_name}, ShareX.ImageEffectsLib") });
                // Every other effect is off so the preview stays quick; the flag must survive too
                if index % 2 == 0 {
                    effect["Enabled"] = json!(false);
                } else {
                    effect["Name"] = json!(format!("effect {index}"));
                }
                effect
            })
            .collect();
        let start = preset_names(s).len();
        let package = s.personal_folder.join("legacy.sxie");
        let config = serde_json::to_vec(&json!({ "Name": "Legacy", "Effects": effects }))
            .map_err(|e| e.to_string())?;
        write_package(&package, &[("Config.json", config)])?;
        drop_package(s, &package)?;
        // 2. Imported as a new selected preset with 51 effects that render without an error
        wait_for(Duration::from_secs(15), "the imported preset", || {
            (preset_names(s).len() == start + 1).then_some(())
        })?;
        wait_for(Duration::from_secs(10), "the name", || {
            (text_of(&mut s.client, "image-effects", "s-fx-preset-name") == "Legacy").then_some(())
        })?;
        wait_for(Duration::from_secs(10), "51 effects", || {
            (effect_names(s).len() == 51).then_some(())
        })?;
        // The preview renders the imported preset (`$TS` waits for the render and then for no error). The size awaited is the
        // one the library gives for this package on the tool's picture, so the previous preset's picture does not pass
        let imported = import_preset_package(&std::fs::read(&package).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?
            .preset;
        let picture = image::open(s.personal_folder.join("fx-sample.png"))
            .map_err(|e| e.to_string())?
            .into_rgba8();
        let (width, height) = picture.dimensions();
        let picture =
            sx_raster::RgbaImage::new(width, height, picture.into_raw()).map_err(|e| e.to_string())?;
        let context = sx_effects::EffectContext::new(true);
        let rendered = sx_effects::apply_preset(effect_catalog(), &imported, &picture, &context)
            .map_err(|e| e.to_string())?
            .image;
        wait_preview(
            &mut s.client,
            &rendered.width().to_string(),
            &rendered.height().to_string(),
        )?;
        assert!(
            !ids(&mut s.client).iter().any(|i| i == "s-fx-preview-error"),
            "the preview has no error"
        );
        // 3. Packaged again: the effects that come out are the ones that went in
        let target = s.personal_folder.join("Legacy-out.sxie");
        press(&mut s.client, "s-fx-package")?;
        wait_id(&mut s.client, "s-fx-02")?;
        fill(&mut s.client, "image-effects", "s-fx-pack-assets", "")?;
        fill(
            &mut s.client,
            "image-effects",
            "s-fx-pack-output",
            &target.to_string_lossy(),
        )?;
        press(&mut s.client, "s-fx-pack-create")?;
        wait_for(Duration::from_secs(15), "the package", || {
            target.exists().then_some(())
        })?;
        let bytes = std::fs::read(&target).map_err(|e| e.to_string())?;
        let written = import_preset_package(&bytes).map_err(|e| e.to_string())?.preset;
        assert_eq!(written.name, "Legacy");
        assert_eq!(written.effects.len(), 51, "all the effects came back");
        // Each effect keeps its class, its Enabled flag and its custom name
        for (index, (entry, id)) in written.effects.iter().zip(&legacy).enumerate() {
            assert_eq!(&entry.effect_id, id, "effect {index} class");
            assert_eq!(entry.enabled, index % 2 != 0, "effect {index} enabled");
            let name = (index % 2 != 0).then(|| format!("effect {index}"));
            assert_eq!(entry.name, name, "effect {index} name");
        }
        Ok(())
    });
}
