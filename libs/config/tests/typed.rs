//! Typed structs over the schema (ADR 0005): defaults, lenient reading, unknown keys, unknown enum names, dictionary
//! order and round trips over the committed fixtures.

use sx_config::typed::{
    ApplicationConfig, HotkeysConfig, Map, UploadersConfig, decode, defaults, defaults_mismatches, encode,
    enums,
};
use sx_config::{decode_text, encode_text};
use sx_sharex_json::{KnownOrRaw, Value, read_json};

/// Reads a committed fixture.
fn fixture(path: &str) -> String {
    std::fs::read_to_string(format!("{}/../../fixtures/{path}", env!("CARGO_MANIFEST_DIR")))
        .unwrap_or_default()
}

/// Covers: [F-SET-01]
#[test]
fn every_class_has_typed_defaults_that_write_back_as_the_schema_defaults() {
    // Scenario: 76 classes, each defaults() -> encode equals default_value
    assert_eq!(defaults_mismatches(), Vec::<&str>::new());
}

/// Covers: [F-SET-01]
#[test]
fn typed_access_reads_the_original_defaults() {
    // Scenario: a few well-known defaults through the typed fields
    let app = defaults::<ApplicationConfig>().unwrap_or_else(|e| panic!("{e}"));
    assert!(app.show_tray);
    assert_eq!(
        app.default_task_settings.job,
        KnownOrRaw::Known(enums::HotkeyType::None)
    );
}

/// Covers: [F-SET-01]
#[test]
fn round_trip_over_every_fixture_keeps_every_key() {
    // Scenario: each fixture is decoded typed and written back; the text equals the normalised input
    let apps = ["settings/application-ai-keys.json"];
    // Every fixture file is round-tripped
    for path in apps {
        let text = fixture(path);
        let typed: ApplicationConfig = decode(&text).unwrap_or_else(|e| panic!("{path}: {e}"));
        let back = encode(&typed).unwrap_or_else(|e| panic!("{path}: {e}"));
        let expected = decode_text("ApplicationConfig", &text).unwrap_or_else(|e| panic!("{path}: {e}"));
        assert_eq!(
            encode_text(&back).ok(),
            encode_text(&expected.value).ok(),
            "{path}"
        );
    }
    // The uploaders fixture carries secrets as placeholders only
    let text = fixture("settings/uploaders-secrets.json");
    let typed: UploadersConfig = decode(&text).unwrap_or_else(|e| panic!("{e}"));
    let expected = decode_text("UploadersConfig", &text).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        encode(&typed).ok().and_then(|v| encode_text(&v).ok()),
        encode_text(&expected.value).ok()
    );
    // The workflow fixtures are HotkeysConfig files
    for name in [
        "ts-default-macos",
        "ts-default-windows",
        "ts-edited-and-missing-task-settings",
    ] {
        let text = fixture(&format!("workflows/{name}.json"));
        let typed: HotkeysConfig = decode(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        let expected = decode_text("HotkeysConfig", &text).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(
            encode(&typed).ok().and_then(|v| encode_text(&v).ok()),
            encode_text(&expected.value).ok(),
            "{name}"
        );
        // The fixtures hold hotkeys
        assert!(!typed.hotkeys.is_empty(), "{name}");
    }
}

/// Covers: [F-SET-01]
#[test]
fn unknown_keys_and_unknown_enum_names_survive_a_round_trip() {
    // Scenario: a key from a newer ShareX and a job name this build does not know
    let text = r#"{ "FromTheFuture": { "a": [1, 2] }, "DefaultTaskSettings": { "Job": "TeleportScreen" } }"#;
    let typed: ApplicationConfig = decode(text).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        typed.default_task_settings.job,
        KnownOrRaw::Raw("TeleportScreen".to_owned())
    );
    // The unknown key sits in `extra`
    assert!(typed.extra.0.iter().any(|(key, _)| key == "FromTheFuture"));
    let back = encode(&typed).unwrap_or_else(|e| panic!("{e}"));
    let object = back.as_object();
    assert!(object.is_some_and(|o| o.get("FromTheFuture").is_some()));
    let job = object
        .and_then(|o| o.get("DefaultTaskSettings"))
        .and_then(Value::as_object)
        .and_then(|o| o.get("Job"))
        .and_then(Value::as_str);
    assert_eq!(job, Some("TeleportScreen"));
}

/// Covers: [F-SET-01]
#[test]
fn a_wrong_typed_value_reads_as_the_default_and_a_dictionary_keeps_its_order() {
    // Scenario: ShowTray holds text; the dictionary keys arrive z, a, m
    let typed: ApplicationConfig = decode(r#"{ "ShowTray": "yes" }"#).unwrap_or_else(|e| panic!("{e}"));
    assert!(typed.show_tray);
    let map: Map<i64> = read_json(r#"{ "z": 1, "a": 2, "m": 3 }"#)
        .ok()
        .and_then(|v| sx_sharex_json::from_value(&v).ok())
        .unwrap_or_default();
    let keys: Vec<&str> = map.0.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(keys, ["z", "a", "m"]);
}

/// Covers: [F-SET-01]
#[test]
fn the_default_image_effect_preset_is_a_canvas_strip_and_a_gradient_text() {
    // Scenario: Original: ImageEffectPreset.GetDefaultPreset() (Canvas margin 0,0,0,30 and DrawText with a gradient)
    let app = defaults::<ApplicationConfig>().unwrap_or_else(|e| panic!("{e}"));
    let image = app.default_task_settings.image_settings.value();
    let presets = image.map(|i| i.image_effect_presets.clone()).unwrap_or_default();
    // One preset with an empty name and two effects
    assert_eq!(presets.len(), 1);
    assert_eq!(presets[0].name, "");
    let effects: Vec<(String, String)> = presets[0]
        .effects
        .iter()
        .filter_map(|e| e.as_object())
        .map(|o| {
            let text = |k: &str| o.get(k).and_then(Value::as_str).unwrap_or_default().to_owned();
            (text("$type"), text("Margin") + &text("Offset"))
        })
        .collect();
    assert_eq!(
        effects,
        [
            (
                "ShareX.ImageEffectsLib.Canvas, ShareX.ImageEffectsLib".to_owned(),
                "0, 0, 0, 30".to_owned()
            ),
            (
                "ShareX.ImageEffectsLib.DrawText, ShareX.ImageEffectsLib".to_owned(),
                "0, 0".to_owned()
            ),
        ]
    );
}

/// U-K08-4: the Studio job is stored under its name and read back; the original jobs keep their numbers.
/// Covers: [F-RL-REC-01]
#[test]
fn the_studio_job_survives_the_settings_file() {
    let read = |text: &str| {
        let typed: ApplicationConfig = decode(text).unwrap_or_else(|e| panic!("{e}"));
        let back = encode(&typed).unwrap_or_else(|e| panic!("{e}"));
        (
            typed.default_task_settings.job,
            encode_text(&back).unwrap_or_default(),
        )
    };
    let (job, text) = read(r#"{ "DefaultTaskSettings": { "Job": "StudioRecording" } }"#);
    assert_eq!(job, KnownOrRaw::Known(enums::HotkeyType::StudioRecording));
    assert!(text.contains(r#""Job": "StudioRecording""#));
    // The last original job is still 81
    let (last, _) = read(r#"{ "DefaultTaskSettings": { "Job": 81 } }"#);
    assert_eq!(last, KnownOrRaw::Known(enums::HotkeyType::AnimatedGifTrimmer));
}
