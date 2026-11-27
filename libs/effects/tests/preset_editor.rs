//! Ports of `$TS packages/core/test/image-effects/preset-editor.test.ts`.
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
    use super::common::{json, obj};
    use sx_color::Rgba;
    use sx_effects::*;
    use sx_sharex_json::Value;

    fn entry(id: &str) -> PresetEntry {
        PresetEntry::new(id, obj(r#"{"Value":1}"#))
    }

    fn ids(state: &EffectsState) -> Vec<&str> {
        state.effects.iter().map(|e| e.effect_id.as_str()).collect()
    }

    /// Covers: [F-FX-03]
    #[test]
    fn a_new_duplicated_or_removed_preset_selects_what_the_original_selects() {
        // Scenario: start empty (one preset appears), add, rename, duplicate, move, remove
        let mut state = normalize_presets(&PresetsState {
            presets: vec![],
            selected: 5,
        });
        assert_eq!((state.presets.len(), state.selected), (1, 0));
        state = rename_preset(&add_preset(&state), "Second");
        let names: Vec<String> = state.presets.iter().map(preset_display_name).collect();
        assert_eq!(
            (names, state.selected),
            (vec!["Unnamed preset".to_owned(), "Second".to_owned()], 1)
        );
        state = duplicate_preset(&state);
        let raw: Vec<&str> = state.presets.iter().map(|p| p.name.as_str()).collect();
        assert_eq!((raw, state.selected), (vec!["", "Second", "Second"], 2));
        // Moving follows the preset; the ends stop
        state = move_preset(&state, Direction::Up);
        assert_eq!(state.selected, 1);
        assert_eq!(
            move_preset(&move_preset(&state, Direction::Up), Direction::Up).selected,
            0
        );
        // Removing the last selected preset selects the new last; removing the only one leaves a fresh preset
        assert_eq!(
            remove_preset(&PresetsState {
                selected: 2,
                ..state.clone()
            })
            .selected,
            1
        );
        let only = PresetsState {
            presets: vec![ImagePreset {
                name: "x".into(),
                effects: vec![],
            }],
            selected: 0,
        };
        assert_eq!(
            remove_preset(&only),
            PresetsState {
                presets: vec![ImagePreset {
                    name: String::new(),
                    effects: vec![]
                }],
                selected: 0
            }
        );
    }

    /// Covers: [F-FX-03]
    #[test]
    fn the_duplicate_is_a_deep_copy() {
        // Scenario: change the copy's parameter; the source stays
        let source = ImagePreset {
            name: "A".into(),
            effects: vec![PresetEntry::new("legacy.Blur", obj(r#"{"Radius":{"x":1}}"#))],
        };
        let mut state = duplicate_preset(&PresetsState {
            presets: vec![source],
            selected: 0,
        });
        let copy = &mut state.presets[1].effects[0];
        // The copy's parameter is an object
        let Some(Value::Object(radius)) = copy.params.get_mut("Radius") else {
            panic!("radius")
        };
        radius.insert("x", Value::from(9_i64));
        let original = state.presets[0].effects[0].params.get("Radius").cloned();
        assert_eq!(original, Some(json(r#"{"x":1}"#)));
    }

    /// Covers: [F-FX-03]
    #[test]
    fn adds_after_the_selection_removes_to_the_neighbour_duplicates_moves_and_clears() {
        let three = EffectsState {
            effects: vec![entry("a"), entry("b"), entry("c")],
            selected: Some(1),
        };
        // Scenario: every command of the effects toolbar
        let added = add_effect(&three, entry("n"));
        assert_eq!((ids(&added), added.selected), (vec!["a", "b", "n", "c"], Some(2)));
        assert_eq!(
            add_effect(
                &EffectsState {
                    selected: None,
                    ..three.clone()
                },
                entry("n")
            )
            .selected,
            Some(3)
        );
        assert_eq!(ids(&remove_effect(&three)), ["a", "c"]);
        assert_eq!(
            remove_effect(&EffectsState {
                selected: Some(2),
                ..three.clone()
            })
            .selected,
            Some(1)
        );
        let single = EffectsState {
            effects: vec![entry("a")],
            selected: Some(0),
        };
        assert_eq!(
            remove_effect(&single),
            EffectsState {
                effects: vec![],
                selected: None
            }
        );
        assert_eq!(ids(&duplicate_effect(&three)), ["a", "b", "b", "c"]);
        assert_eq!(ids(&move_effect(&three, Direction::Down)), ["a", "c", "b"]);
        // Already first: moving up changes nothing
        assert_eq!(
            ids(&move_effect(
                &EffectsState {
                    selected: Some(0),
                    ..three.clone()
                },
                Direction::Up
            )),
            ["a", "b", "c"]
        );
        assert_eq!(
            clear_effects(),
            EffectsState {
                effects: vec![],
                selected: None
            }
        );
        // Nothing selected: remove, duplicate and move leave the list alone
        let none = EffectsState {
            selected: None,
            ..three.clone()
        };
        assert_eq!(
            (
                remove_effect(&none),
                duplicate_effect(&none),
                move_effect(&none, Direction::Down)
            ),
            (none.clone(), none.clone(), none)
        );
    }

    /// Covers: [F-FX-03]
    #[test]
    fn new_legacy_entries_carry_the_originals_type_parameters_and_names_are_set_on_the_entry() {
        // Scenario: Canvas entry, set a parameter, display names
        let created = new_entry_for("legacy.Canvas");
        assert_eq!(created.effect_id, "legacy.Canvas");
        assert!(created.enabled);
        assert_eq!(
            created.type_name.as_deref(),
            Some("ShareX.ImageEffectsLib.Canvas, ShareX.ImageEffectsLib")
        );
        let edited = set_entry_param(&created, "Margin", Value::String("1, 2, 3, 4".into()));
        assert_eq!(edited.params, obj(r#"{"Margin":"1, 2, 3, 4"}"#));
        let named = PresetEntry {
            name: Some("Mine".into()),
            ..created.clone()
        };
        assert_eq!(effect_display_name(&created, Some("Canvas")), "Canvas");
        assert_eq!(effect_display_name(&named, Some("Canvas")), "Mine");
        assert_eq!(effect_display_name(&entry("unknown.Foo"), None), "Foo");
        // A catalog id has no `$type`
        assert_eq!(new_entry_for("brightness").type_name, None);
    }

    /// Covers: [F-FX-03]
    #[test]
    fn colours_integer_lists_and_gradients_round_trip_in_the_converter_text() {
        // Scenario: opaque and translucent colours, point / margins, a two-stop gradient
        assert_eq!(
            format_stored_color(Rgba {
                r: 1,
                g: 2,
                b: 3,
                a: 255
            }),
            "1, 2, 3"
        );
        assert_eq!(
            format_stored_color(Rgba {
                r: 1,
                g: 2,
                b: 3,
                a: 128
            }),
            "128, 1, 2, 3"
        );
        assert_eq!(
            parse_int_list(&json(r#""0, 0, 0, 30""#), 4),
            Some(vec![0, 0, 0, 30])
        );
        assert_eq!(parse_int_list(&json(r#""1, x""#), 2), None);
        assert_eq!(parse_int_list(&json(r#""1, 2, 3""#), 2), None);
        assert_eq!(parse_int_list(&json("5"), 2), None);
        assert_eq!(format_int_list(&[4, -5]), "4, -5");
        let text = r#"{"Type":"Horizontal","Colors":[{"Color":"255, 0, 0","Location":0},{"Color":"0, 0, 255","Location":100}]}"#;
        let gradient = gradient_from_stored(Some(&json(text)));
        assert_eq!(gradient_to_stored(&gradient), json(text));
        // A missing gradient is the black-to-white default
        assert_eq!(gradient_from_stored(None).colors.len(), 2);
    }

    /// Covers: [F-FX-03]
    #[test]
    fn the_sample_picture_is_720_by_480_dark_at_the_corners_and_coloured_at_the_centre() {
        // Scenario: probe three pixels
        let sample = create_sample_image().unwrap();
        let at = |x: usize, y: usize| sample.data()[(y * 720 + x) * 4..(y * 720 + x) * 4 + 4].to_vec();
        assert_eq!(
            (sample.width(), sample.height(), at(0, 0)[0], at(360, 240)[3]),
            (720, 480, 39, 255)
        );
        assert!(at(360, 240)[2] > 200);
    }
}
