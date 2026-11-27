//! Every effect fixture under `fixtures/oracle/effects/**` (the `$TS` goldens of the batch cards) has an id and category the
//! framework can register, look up and put in a preset that rewrites byte-identically.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::wildcard_enum_match_arm,
    clippy::print_stdout,
    clippy::match_single_binding
)]

mod common;

mod framework {
    use super::common::{brighten, json};
    use std::path::PathBuf;
    use sx_effects::*;
    use sx_sharex_json::{Value, WriteOptions, write_json};

    /// `(id, category)` of every fixture file, in directory order.
    fn fixtures() -> Vec<(String, String)> {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/oracle/effects");
        let mut found = Vec::new();
        // One folder per category
        for folder in std::fs::read_dir(&root).unwrap() {
            let folder = folder.unwrap().path();
            // The summary file sits beside the folders
            if !folder.is_dir() {
                continue;
            }
            // One JSON file per effect
            for file in std::fs::read_dir(&folder).unwrap() {
                let file = file.unwrap().path();
                let parsed: serde_json::Value =
                    serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
                let id = parsed["id"].as_str().unwrap().to_owned();
                let category = parsed["category"].as_str().unwrap().to_owned();
                // The folder name is the category
                assert_eq!(folder.file_name().unwrap().to_str().unwrap(), category, "{id}");
                // Source and results are present for the golden harness
                assert!(
                    parsed["source"]["rgba"].is_string() && parsed["results"].is_object(),
                    "{id}"
                );
                found.push((id, category));
            }
        }
        found.sort();
        found
    }

    fn category_of(name: &str) -> EffectCategory {
        match name {
            "manipulations" => EffectCategory::Manipulations,
            "adjustments" => EffectCategory::Adjustments,
            "filters" => EffectCategory::Filters,
            "drawings" => EffectCategory::Drawings,
            other => panic!("unknown category {other}"),
        }
    }

    /// Covers: [F-FX-02]
    #[test]
    fn all_281_fixture_effects_register_without_a_clash_and_group_by_their_category() {
        let all = fixtures();
        assert_eq!(all.len(), 281);
        let batch = all
            .iter()
            .map(|(id, category)| brighten(id, id, category_of(category)))
            .collect();
        let catalog = create_effect_catalog(vec![batch]).unwrap();
        assert_eq!(catalog.definitions().len(), 281);
        // Every id is found, ignoring case, in the category of its folder
        for (id, category) in &all {
            let found = catalog.get(&id.to_uppercase()).unwrap();
            assert_eq!(found.category(), category_of(category), "{id}");
        }
        // The categories add up
        let total: usize = [
            EffectCategory::Manipulations,
            EffectCategory::Adjustments,
            EffectCategory::Filters,
            EffectCategory::Drawings,
        ]
        .iter()
        .map(|c| catalog.by_category(*c).len())
        .sum();
        assert_eq!(total, 281);
    }

    /// Covers: [F-FX-05]
    #[test]
    fn a_preset_naming_every_fixture_effect_round_trips_unchanged() {
        // One entry per fixture effect, with a distinct Amount and alternating Enabled
        let entries: Vec<String> = fixtures()
            .iter()
            .enumerate()
            .map(|(i, (id, _))| format!(r#"{{"$type":"ShareX.ImageEffectsLib.{id}, ShareX.ImageEffectsLib","Amount":{i}.50,"Enabled":{}}}"#, i % 2 == 0))
            .collect();
        let text = format!(r#"{{"name":"all","effects":[{}]}}"#, entries.join(","));
        let parsed = json(&text);
        // The preset text must parse to an object
        let Value::Object(root) = &parsed else {
            panic!("object")
        };
        // and hold its entries under `effects`
        let Some(Value::Array(items)) = root.get("effects") else {
            panic!("array")
        };
        let preset = preset_from_stored("all", items);
        assert_eq!(preset.effects.len(), 281);
        assert_eq!(
            write_json(&preset_to_stored(&preset), WriteOptions::default()).unwrap(),
            write_json(&parsed, WriteOptions::default()).unwrap()
        );
    }
}
