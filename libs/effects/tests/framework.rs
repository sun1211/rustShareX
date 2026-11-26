//! Ports of `$TS packages/core/test/image-effects/framework.test.ts` (the `.sxie` zip rules are covered by `sx-zip-safe`).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::wildcard_enum_match_arm
)]

mod common;

mod framework {
    use super::common::{brighten, json, obj, pixel};
    use sx_color::Rgba;
    use sx_effects::helpers::{color_of, num};
    use sx_effects::*;
    use sx_sharex_json::{Value, WriteOptions, write_json};

    /// Covers: [F-FX-02]
    #[test]
    fn rounds_int_sliders_half_to_even_narrows_float_sliders_and_falls_back_to_defaults_for_wrong_types() {
        let o = SliderOptions::default();
        let params = vec![
            int_slider("i", "I", 0.0, 10.0, 3.0, &o),
            float_slider("f", "F", 0.0, 1.0, 0.5, &o),
            bool_param("b", "B", true, None),
            text_param("t", "T", "x", None),
            file_path_param("p", "P", "d.png", Some("*.png"), None),
        ];
        // 2.5 → 2 (even), 3.5 → 4; float 0.1 becomes the single-precision value
        assert_eq!(
            num(&resolve_values(&params, Some(&obj(r#"{"i":2.5}"#))), "i"),
            2.0
        );
        assert_eq!(
            num(&resolve_values(&params, Some(&obj(r#"{"i":3.5}"#))), "i"),
            4.0
        );
        assert_eq!(
            num(&resolve_values(&params, Some(&obj(r#"{"f":0.1}"#))), "f"),
            f64::from(0.1f32)
        );
        // Wrong types and missing keys give the defaults; unknown keys are dropped
        let resolved = resolve_values(&params, Some(&obj(r#"{"i":"7","b":1,"t":5,"extra":9}"#)));
        assert_eq!(resolved, obj(r#"{"i":3,"f":0.5,"b":true,"t":"x","p":"d.png"}"#));
        assert_eq!(resolve_values(&params, None), default_values(&params));
    }

    /// Covers: [F-FX-02]
    #[test]
    fn rounds_int_numerics_away_from_zero_and_passes_double_numerics_through() {
        let o = NumericOptions::default();
        let params = vec![
            int_numeric("n", "N", -10.0, 10.0, 0.0, &o),
            double_numeric("d", "D", -1.0, 1.0, 0.25, &o),
        ];
        assert_eq!(
            num(&resolve_values(&params, Some(&obj(r#"{"n":2.5}"#))), "n"),
            3.0
        );
        assert_eq!(
            num(&resolve_values(&params, Some(&obj(r#"{"n":-2.5}"#))), "n"),
            -3.0
        );
        assert_eq!(
            num(&resolve_values(&params, Some(&obj(r#"{"d":0.125}"#))), "d"),
            0.125
        );
        // Defaults of the builders: formats "0" and "0.0"
        let formats: Vec<&str> = params
            .iter()
            // Only numeric parameters carry a format string
            .map(|p| match &p.kind {
                ParamKind::IntNumeric(n) | ParamKind::DoubleNumeric(n) => n.format_string.as_str(),
                other => panic!("not numeric: {other:?}"),
            })
            .collect();
        assert_eq!(formats, ["0", "0.0"]);
    }

    /// Covers: [F-FX-02]
    #[test]
    fn enum_values_must_be_options_colors_must_have_four_channels_the_enum_default_must_exist() {
        // 1. A schema with an enum (default B) and a colour
        let params = vec![
            enum_param("mode", "Mode", "B", &[("A label", "A"), ("B label", "B")], None).unwrap(),
            color_param(
                "c",
                "C",
                Rgba {
                    r: 1,
                    g: 2,
                    b: 3,
                    a: 255,
                },
                None,
            ),
        ];
        // Resolves the raw JSON and returns the "mode" string, failing on any other value
        let text = |raw: &str| match resolve_values(&params, Some(&obj(raw))).get("mode") {
            Some(Value::String(s)) => s.clone(),
            other => panic!("{other:?}"),
        };
        assert_eq!(text(r#"{"mode":"A"}"#), "A");
        assert_eq!(text(r#"{"mode":"Z"}"#), "B");
        let c = |raw: &str| color_of(&resolve_values(&params, Some(&obj(raw))), "c");
        assert_eq!(
            c(r#"{"c":{"r":9,"g":8,"b":7,"a":6}}"#),
            Rgba {
                r: 9,
                g: 8,
                b: 7,
                a: 6
            }
        );
        assert_eq!(
            c(r#"{"c":{"r":9}}"#),
            Rgba {
                r: 1,
                g: 2,
                b: 3,
                a: 255
            }
        );
        // The original throws for a default that is not in the list
        assert!(matches!(
            enum_param("m", "M", "Q", &[("A", "A")], None),
            Err(EffectError::EnumDefaultMissing { .. })
        ));
    }

    /// Covers: [F-FX-02]
    #[test]
    fn browser_label_adds_an_ellipsis_for_effects_that_open_a_panel() {
        // A previewable effect opens a panel, so its label ends with an ellipsis
        assert_eq!(browser_label("Blur", ExecutionMode::Previewable), "Blur...");
        assert_eq!(browser_label("Invert", ExecutionMode::Immediate), "Invert");
        let effect = brighten("brightness", "Brightness", EffectCategory::Adjustments);
        assert!(has_parameters(effect.parameters()));
        assert!(!has_parameters(&[]));
    }

    /// Covers: [F-FX-02]
    #[test]
    fn looks_effects_up_case_insensitively_groups_by_category_and_rejects_duplicate_ids() {
        let catalog = create_effect_catalog(vec![
            vec![brighten("brightness", "Brightness", EffectCategory::Adjustments)],
            vec![brighten("blur", "Blur", EffectCategory::Filters)],
        ])
        .unwrap();
        assert_eq!(
            catalog.get("BRIGHTNESS").map(|e| e.name().to_owned()),
            Some("Brightness".into())
        );
        let filters: Vec<&str> = catalog
            .by_category(EffectCategory::Filters)
            .iter()
            .map(|e| e.id())
            .collect();
        assert_eq!(filters, ["blur"]);
        assert!(catalog.by_category(EffectCategory::Drawings).is_empty());
        // Ids are unique ignoring case
        let duplicate = create_effect_catalog(vec![
            vec![brighten("brightness", "Brightness", EffectCategory::Adjustments)],
            vec![brighten("Brightness", "Brightness", EffectCategory::Adjustments)],
        ]);
        assert!(matches!(duplicate, Err(EffectError::DuplicateId(_))));
        // The built-in catalog is built from batches without a clash (empty until the batch cards fill it)
        assert!(create_effect_catalog(built_in_batches()).is_ok());
        assert_eq!(
            effect_catalog().definitions().len(),
            built_in_batches().concat().len()
        );
    }

    /// Covers: [F-FX-02]
    #[test]
    fn applies_enabled_effects_in_order_on_a_copy_skips_disabled_and_unknown_ones_and_reports_them() {
        let catalog = create_effect_catalog(vec![vec![brighten(
            "brightness",
            "Brightness",
            EffectCategory::Adjustments,
        )]])
        .unwrap();
        let source = pixel(10);
        let preset = preset_from_stored(
            "p",
            &[
                json(r#"{"$type":"legacy-not-ported","Foo":1}"#),
                json(r#"{"$type":"Brightness","Enabled":false}"#),
            ],
        );
        // Catalog ids directly for the three catalog entries, then the two stored ones
        let mut entries = vec![
            PresetEntry::new("brightness", obj(r#"{"amount":5}"#)),
            PresetEntry {
                enabled: false,
                ..PresetEntry::new("brightness", obj(r#"{"amount":100}"#))
            },
            PresetEntry::new("brightness", obj(r#"{"amount":7.5}"#)),
        ];
        entries.extend(preset.effects.iter().cloned());
        let result = apply_preset(
            &catalog,
            &ImagePreset {
                name: "p".into(),
                effects: entries,
            },
            &source,
            &EffectContext::new(false),
        )
        .unwrap();
        // 10 + 5 = 15, + float32(7.5) = 22.5 → rounds half to even (22); the source is untouched
        assert_eq!(result.image.data()[0], 22);
        assert_eq!(source.data()[0], 10);
        assert_eq!(result.skipped, ["unknown.legacy-not-ported"]);
        assert!(
            apply_effect(&catalog, "nope", &source, None, &EffectContext::new(true))
                .unwrap()
                .is_none()
        );
    }

    /// Covers: [F-FX-02]
    #[test]
    fn stops_applying_when_the_signal_is_aborted() {
        // A catalog with one effect, applied through a preset below
        let catalog = create_effect_catalog(vec![vec![brighten(
            "brightness",
            "Brightness",
            EffectCategory::Adjustments,
        )]])
        .unwrap();
        let preset = ImagePreset {
            name: "p".into(),
            effects: vec![PresetEntry::new("brightness", obj(r#"{"amount":5}"#))],
        };
        let context = EffectContext::new(true);
        context.cancel();
        let result = apply_preset(&catalog, &preset, &pixel(1), &context).unwrap();
        assert_eq!(result.image.data()[0], 1);
    }

    fn stored() -> Vec<Value> {
        vec![
            json(r#"{"$type":"Brightness","Value":0.25,"Enabled":true}"#),
            json(r#"{"$type":"Canvas","Margin":{"Left":0,"Top":0,"Right":0,"Bottom":30},"Name":"pad"}"#),
            json(r#"{"$type":"SomethingNew","Zeta":[1,2],"Alpha":"x","Enabled":false}"#),
        ]
    }

    /// Covers: [F-FX-05]
    #[test]
    fn resolves_known_type_names_to_legacy_ids_and_unknown_ones_to_unknown_ids() {
        // 1. Read the three stored effects (two known, one this build does not have)
        let entries: Vec<PresetEntry> = stored().iter().map(preset_entry_from_stored).collect();
        let ids: Vec<&str> = entries.iter().map(|e| e.effect_id.as_str()).collect();
        assert_eq!(
            ids,
            ["legacy.Brightness", "legacy.Canvas", "unknown.SomethingNew"]
        );
        let enabled: Vec<bool> = entries.iter().map(|e| e.enabled).collect();
        assert_eq!(enabled, [true, true, false]);
        assert_eq!(entries[1].name.as_deref(), Some("pad"));
        assert_eq!(entries[0].params, obj(r#"{"Value":0.25}"#));
        assert_eq!(legacy_type_of("legacy.Canvas"), Some("Canvas"));
        assert_eq!(legacy_type_of("brightness"), None);
        assert_eq!(
            (
                LEGACY_EFFECTS.len(),
                is_known_legacy_type("Sepia"),
                is_known_legacy_type("Nope")
            ),
            (51, true, false)
        );
    }

    /// Covers: [F-FX-05]
    #[test]
    fn an_untouched_entry_is_written_back_identically_including_key_order_explicit_members_and_unknown_properties()
     {
        let preset = preset_from_stored("n", &stored());
        let written = preset_to_stored(&preset);
        // Same members, same order, same literals
        assert_eq!(
            write_json(&written, WriteOptions::default()).unwrap(),
            write_json(
                &Value::Object(
                    [
                        ("name".to_owned(), "n".to_owned().into()),
                        ("effects".to_owned(), Value::Array(stored()))
                    ]
                    .into_iter()
                    .collect()
                ),
                WriteOptions::default()
            )
            .unwrap()
        );
    }

    /// Covers: [F-FX-05]
    #[test]
    fn edits_are_written_toggling_enabled_a_changed_value_and_a_new_property_after_the_stored_ones() {
        let entry = preset_entry_from_stored(&json(r#"{"$type":"Brightness","Value":0.25}"#));
        // Disabling adds Enabled: false; new keys come after the stored ones, base members last
        let edited = PresetEntry {
            enabled: false,
            params: obj(r#"{"Value":0.5,"Extra":1}"#),
            ..entry.clone()
        };
        assert_eq!(
            write_json(
                &Value::Object(preset_entry_to_stored(&edited)),
                WriteOptions::default()
            )
            .unwrap(),
            write_json(
                &json(r#"{"$type":"Brightness","Value":0.5,"Extra":1,"Enabled":false}"#),
                WriteOptions::default()
            )
            .unwrap()
        );
        // Re-enabling drops the member again when it was not stored explicitly
        assert_eq!(
            preset_entry_to_stored(&entry),
            obj(r#"{"$type":"Brightness","Value":0.25}"#)
        );
    }

    /// Covers: [F-FX-05]
    #[test]
    fn accepts_assembly_qualified_type_names_and_keeps_them_as_stored() {
        let entry = preset_entry_from_stored(&json(
            r#"{"$type":"ShareX.ImageEffectsLib.Sepia, ShareX.ImageEffectsLib","Value":1}"#,
        ));
        assert_eq!(entry.effect_id, "legacy.Sepia");
        assert_eq!(
            preset_entry_to_stored(&entry).get("$type"),
            Some(&Value::String(
                "ShareX.ImageEffectsLib.Sepia, ShareX.ImageEffectsLib".into()
            ))
        );
    }

    /// Covers: [FS-14-11]
    #[test]
    fn a_preset_with_every_legacy_effect_is_written_back_byte_equivalent() {
        // 1. All 51 legacy classes, assembly-qualified like the original writes them, with stored properties,
        //    alternating Enabled / Name members so both optional base members are exercised
        let effects: Vec<String> = LEGACY_EFFECTS
            .iter()
            .enumerate()
            .map(|(index, effect)| {
                // Alternate a disabled flag and a custom name so both stored extras are covered
                let extra = if index % 2 == 0 { r#""Enabled": false"#.to_owned() } else { format!(r#""Name": "effect {index}""#) };
                format!(
                    r#"{{"$type":"ShareX.ImageEffectsLib.{}, ShareX.ImageEffectsLib","Margin":"0, 0, 0, 30","Amount":0.10,"Nested":{{"z":1,"a":[1,{{"k":null}}]}},{extra}}}"#,
                    effect.type_name
                )
            })
            .collect();
        let text = format!(
            r#"{{"name":"every legacy effect","effects":[{}]}}"#,
            effects.join(",")
        );
        // 2. Read and write it back: nothing is reordered, dropped or re-typed
        let parsed = json(&text);
        // The preset text must parse to an object
        let Value::Object(root) = &parsed else {
            panic!("object")
        };
        // and hold its entries under `effects`
        let Some(Value::Array(items)) = root.get("effects") else {
            panic!("array")
        };
        let preset = preset_from_stored("every legacy effect", items);
        assert!(preset.effects.iter().all(|e| e.effect_id.starts_with("legacy.")));
        assert_eq!(preset.effects.len(), 51);
        assert_eq!(
            write_json(&preset_to_stored(&preset), WriteOptions::default()).unwrap(),
            write_json(&parsed, WriteOptions::default()).unwrap()
        );
    }

    /// Covers: [F-FX-05]
    #[test]
    fn keeps_values_that_are_not_objects_as_an_unknown_entry() {
        assert_eq!(preset_entry_from_stored(&json("42")).effect_id, "unknown.");
    }
}
