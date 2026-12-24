//! Ported from: `$TS packages/core/test/settings/codec.test.ts` (12 cases → 12 tests) and the "versions and
//! migrations" block of `$TS packages/core/test/workflows/workflows.test.ts`, plus Rust-only edge cases and the
//! generated "every setting key" tests (testing.md §6).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sx_config::migrations::{
    MigrationContext, clamp_hotkey_repeat_limit, fix_ffmpeg_sources, migrate_application_config,
    migrate_hotkeys_config, strip_upload_from_after_capture,
};
use sx_config::versions::{compare_versions, is_first_run, is_upgrade, is_upgrade_from};
use sx_config::{
    ConfigError, Def, Issue, Reason, Ty, application, class, decode_class, decode_text, default_value,
    encode_text, generated,
};
use sx_sharex_json::{Value, read_json};

/// Reads JSON text that the test wrote.
fn json(text: &str) -> Value {
    read_json(text).unwrap()
}

/// The value of a member path (`A.B.C`) of an object tree.
fn at<'a>(value: &'a Value, path: &str) -> &'a Value {
    let mut current = value;
    // Walk one member per path segment
    for key in path.split('.') {
        current = current.as_object().unwrap().get(key).unwrap();
    }
    current
}

/// Sets a member path of an object tree.
fn set(value: &mut Value, path: &str, new: Value) {
    // A top-level key has no parent path
    let (parent, last) = path.rsplit_once('.').unwrap_or(("", path));
    let mut current = value;
    // Descend to the parent object
    for key in parent.split('.').filter(|key| !key.is_empty()) {
        current = current.as_object_mut().unwrap().get_mut(key).unwrap();
    }
    current.as_object_mut().unwrap().insert(last, new);
}

/// A default `ApplicationConfig` with the given stored version.
fn config(version: Option<&str>) -> Value {
    let mut config = application::create().unwrap();
    // A file that was never saved has no version at all
    let stored = version.map_or(Value::Null, Value::from);
    config
        .as_object_mut()
        .unwrap()
        .insert("ApplicationVersion", stored);
    config
}

/// The migration context of the `$TS` test.
fn ctx() -> MigrationContext {
    MigrationContext {
        current_version: "21.0.0".to_owned(),
        disable_upload: false,
        is_64_bit: true,
    }
}

/// Covers: [F-SET-01] [F-SET-02] [F-SET-03]
#[test]
fn covers_every_stored_key_of_the_reference() {
    // Ported: $TS codec.test.ts "covers every stored key of the reference" (76 classes, 989 + 3 rebuild keys) and the 6 keys
    // of the Studio, which `$TS` does not have (X19, plan v8)
    assert_eq!(generated::CLASSES.len(), 76);
    let keys: usize = generated::CLASSES.iter().map(|c| c.fields.len()).sum();
    assert_eq!(keys, 992 + 6);
}

/// Covers: [F-SET-01]
#[test]
fn has_unique_keys_per_class() {
    // Ported: $TS codec.test.ts "has unique keys and names per class"
    for class in generated::CLASSES {
        let mut keys: Vec<&str> = class.fields.iter().map(|f| f.key).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), class.fields.len(), "{}", class.name);
    }
}

/// Covers: [F-SET-01]
#[test]
fn creates_defaults_for_every_class() {
    // Ported: $TS codec.test.ts "creates defaults for every class"
    for class in generated::CLASSES {
        let value = default_value(class.name).unwrap();
        assert!(value.as_object().is_some(), "{}", class.name);
        // A default read back through the decoder changes nothing and reports nothing
        let decoded = decode_class(class.name, &value).unwrap();
        assert_eq!(decoded.issues, vec![], "{}", class.name);
        assert_eq!(decoded.value, value, "{}", class.name);
    }
}

/// Covers: [F-SET-19]
#[test]
fn marks_secret_fields() {
    // Ported: $TS codec.test.ts "marks secret fields" (the reference lists 48 + 3 + 6 secret rows)
    let secrets = generated::CLASSES
        .iter()
        .flat_map(|c| c.fields.iter())
        .filter(|f| f.secret)
        .count();
    assert!(secrets > 40, "{secrets}");
}

/// Covers: [F-SET-01]
#[test]
fn matches_known_defaults() {
    // Ported: $TS codec.test.ts "matches known defaults"
    let task = default_value("TaskSettings").unwrap();
    assert_eq!(at(&task, "UseDefaultAfterCaptureJob"), &Value::Bool(true));
    assert_eq!(
        at(&task, "AfterCaptureJob").as_str(),
        Some("CopyImageToClipboard, SaveImageToFile")
    );
    assert_eq!(at(&task, "AfterUploadJob").as_str(), Some("CopyURLToClipboard"));
    assert_eq!(at(&task, "ImageDestination").as_str(), Some("Imgur"));
    assert_eq!(
        at(&task, "GeneralSettings.ToastWindowDuration").as_f64(),
        Some(3.0)
    );
    // The toast buttons are the four of NotificationActionButton.CreateDefaultButtons()
    let buttons = at(&task, "GeneralSettings.ToastWindowButtons")
        .as_array()
        .unwrap();
    let actions: Vec<&str> = buttons
        .iter()
        .map(|b| at(b, "Action").as_str().unwrap())
        .collect();
    assert_eq!(
        actions,
        ["CopyImageToClipboard", "AnnotateImage", "PinToScreen", "Upload"]
    );
    // Nine quick-task presets, one of them the separator
    let app = application::create().unwrap();
    assert_eq!(at(&app, "QuickTaskPresets").as_array().unwrap().len(), 9);
}

/// Covers: [F-SET-01] [F-SET-02] [F-SET-03]
#[test]
fn round_trips_defaults_for_all_three_files() {
    // Ported: $TS codec.test.ts "round-trips defaults for all three files"
    for class_name in ["ApplicationConfig", "HotkeysConfig", "UploadersConfig"] {
        let first = encode_text(&default_value(class_name).unwrap()).unwrap();
        let decoded = decode_text(class_name, &first).unwrap();
        assert_eq!(decoded.issues, vec![], "{class_name}");
        // Writing the decoded value gives the same text again
        assert_eq!(encode_text(&decoded.value).unwrap(), first, "{class_name}");
    }
}

/// Covers: [F-SET-07]
#[test]
fn keeps_unknown_keys_unknown_enum_strings_and_unknown_shapes() {
    // Ported: $TS codec.test.ts "keeps unknown keys, unknown enum strings and unknown shapes"
    let mut base = application::create().unwrap();
    {
        let object = base.as_object_mut().unwrap();
        object.insert("FutureSetting", json(r#"{"a":[1,2]}"#));
        object.insert("UpdateChannel", Value::from("Nightly"));
        object.insert("RebuildVersion", Value::from("0.1.0"));
    }
    let decoded = decode_text("ApplicationConfig", &encode_text(&base).unwrap()).unwrap();
    // The unknown enum name is reported, not rejected
    assert!(
        decoded.issues.iter().any(|i| i.reason == Reason::UnknownEnum),
        "{:?}",
        decoded.issues
    );
    assert_eq!(at(&decoded.value, "UpdateChannel").as_str(), Some("Nightly"));
    // A second write still has all three
    let again = json(&encode_text(&decoded.value).unwrap());
    assert_eq!(at(&again, "UpdateChannel").as_str(), Some("Nightly"));
    assert_eq!(at(&again, "FutureSetting"), &json(r#"{"a":[1,2]}"#));
    assert_eq!(at(&again, "RebuildVersion").as_str(), Some("0.1.0"));
}

/// Covers: [F-SET-07]
#[test]
fn falls_back_to_the_default_on_a_wrong_typed_value_and_reports_it() {
    // Ported: $TS codec.test.ts "falls back to the default on a wrong-typed value and reports it"
    let input = json(r#"{"PlaySoundAfterCapture":"maybe","ToastWindowDuration":"4.5"}"#);
    let decoded = decode_class("TaskSettingsGeneral", &input).unwrap();
    assert_eq!(at(&decoded.value, "PlaySoundAfterCapture"), &Value::Bool(true));
    // A numeric string is accepted as a number, like Newtonsoft
    assert_eq!(at(&decoded.value, "ToastWindowDuration").as_f64(), Some(4.5));
    assert_eq!(
        decoded.issues,
        vec![Issue {
            path: "PlaySoundAfterCapture".to_owned(),
            reason: Reason::WrongType
        }]
    );
}

/// Covers: [FS-02-02]
#[test]
fn reads_null_as_absent_and_nested_objects_leniently() {
    // Ported: $TS codec.test.ts "reads null as undefined and nested objects leniently"
    let button = decode_class(
        "NotificationActionButton",
        &json(r#"{"Action":"OpenUrl","Label":null}"#),
    )
    .unwrap();
    assert_eq!(at(&button.value, "Label"), &Value::Null);
    assert_eq!(at(&button.value, "Action").as_str(), Some("OpenUrl"));
    // A number where an object is expected is reported and the nested defaults are used
    let bad = decode_text("ApplicationConfig", r#"{"DefaultTaskSettings": 5}"#).unwrap();
    assert_eq!(
        bad.issues[0],
        Issue {
            path: "DefaultTaskSettings".to_owned(),
            reason: Reason::WrongType
        }
    );
    assert_eq!(
        at(&bad.value, "DefaultTaskSettings.UseDefaultAfterCaptureJob"),
        &Value::Bool(true)
    );
}

/// Covers: [F-SET-01]
#[test]
fn writes_floats_as_3_0_like_newtonsoft_and_nulls_for_missing_reference_values() {
    // Ported: $TS codec.test.ts "writes floats as 3.0 like Newtonsoft and nulls for missing reference values"
    let text = encode_text(&application::create().unwrap()).unwrap();
    assert!(text.contains("\"ToastWindowDuration\": 3.0"), "float literal");
    assert!(text.contains("\"Label\": null"), "null reference value");
}

/// Covers: [F-SET-07]
#[test]
fn accepts_numeric_flag_masks_and_enum_indexes() {
    // Ported: $TS codec.test.ts "accepts numeric flag masks and enum indexes"
    let task = decode_class("TaskSettings", &json(r#"{"AfterCaptureJob": 288}"#)).unwrap();
    assert_eq!(
        at(&task.value, "AfterCaptureJob").as_str(),
        Some("CopyImageToClipboard, SaveImageToFile")
    );
    // A plain enum is read by its numeric value (UpdateChannel: Release = 0, PreRelease = 1)
    let app = decode_text("ApplicationConfig", r#"{"UpdateChannel": 1}"#).unwrap();
    assert_eq!(at(&app.value, "UpdateChannel").as_str(), Some("PreRelease"));
    // A mask with a bit no member names stays a number in text form, as `Enum.ToString` does
    let odd = decode_class("TaskSettings", &json(r#"{"AfterCaptureJob": 4194336}"#)).unwrap();
    assert_eq!(at(&odd.value, "AfterCaptureJob").as_str(), Some("4194336"));
}

/// Covers: [F-SET-01]
#[test]
fn keeps_opaque_system_drawing_values_untouched() {
    // Ported: $TS codec.test.ts "keeps opaque System.Drawing values untouched"
    let decoded = decode_class(
        "MouseHighlighterOptions",
        &json(r#"{"PrimaryColor":{"A":166,"R":54},"Radius":30.0}"#),
    )
    .unwrap();
    assert_eq!(at(&decoded.value, "PrimaryColor"), &json(r#"{"A":166,"R":54}"#));
}

/// Covers: [F-SET-08]
#[test]
fn compares_versions_with_missing_components_as_0() {
    // Ported: $TS workflows.test.ts "compares versions with missing components as 0"
    assert_eq!(compare_versions("21.0", "21.0.0.0"), 0);
    assert_eq!(compare_versions("15.0.1", "15.0.10"), -1);
    assert_eq!(compare_versions("16", "15.9.9"), 1);
    // Edge: an empty or non-numeric version counts as 0.0.0.0
    assert_eq!(compare_versions("", "0"), 0);
    assert_eq!(compare_versions("abc", "0.0.0.1"), -1);
}

/// Covers: [F-SET-08]
#[test]
fn detects_upgrades_and_a_file_written_by_this_build_triggers_no_migration() {
    // Ported: $TS workflows.test.ts "detects upgrades; a file written by this build triggers no migration"
    assert!(!is_upgrade(None, "21.0.0"));
    assert!(!is_upgrade(Some("21.0.0"), "21.0.0"));
    assert!(is_upgrade_from(Some("15.0.1"), "21.0.0", "15.0.1"));
    assert!(!is_upgrade_from(Some("16.0.0"), "21.0.0", "15.0.1"));
    // A file without a stored version is a first run, an empty one too
    assert!(is_first_run(None));
    assert!(is_first_run(Some("")));
    assert!(!is_first_run(Some("21.0.0")));
    // FS-02-09: nothing changes in a file the rebuild wrote (ApplicationVersion 21.x plus RebuildVersion)
    let mut written = config(Some("21.0.0"));
    written
        .as_object_mut()
        .unwrap()
        .insert("RebuildVersion", Value::from("2.0.0"));
    let before = written.clone();
    migrate_application_config(&mut written, &ctx());
    assert_eq!(written, before);
}

/// Covers: [F-SET-09]
#[test]
fn strips_upload_under_policy_disable_upload() {
    // Ported: $TS workflows.test.ts "strips upload under policy DisableUpload"
    let mut task = default_value("TaskSettings").unwrap();
    set(
        &mut task,
        "AfterCaptureJob",
        Value::from("SaveImageToFile, UploadImageToHost"),
    );
    strip_upload_from_after_capture(&mut task);
    assert_eq!(at(&task, "AfterCaptureJob").as_str(), Some("SaveImageToFile"));
    // Only the upload flag: the result is "None", never an empty string
    let mut config = config(Some("21.0.0"));
    set(
        &mut config,
        "DefaultTaskSettings.AfterCaptureJob",
        Value::from("UploadImageToHost"),
    );
    migrate_application_config(
        &mut config,
        &MigrationContext {
            disable_upload: true,
            ..ctx()
        },
    );
    assert_eq!(
        at(&config, "DefaultTaskSettings.AfterCaptureJob").as_str(),
        Some("None")
    );
}

/// Covers: [F-SET-09]
#[test]
fn migration_14_1_2_forces_the_custom_ffmpeg_cli_path_on_a_32_bit_os_only() {
    // Ported: $TS workflows.test.ts "14.1.2: forces the custom FFmpeg CLI path on a 32-bit OS only"
    let mut with_path = config(Some("14.1.0"));
    set(
        &mut with_path,
        "DefaultTaskSettings.CaptureSettings.FFmpegOptions.CLIPath",
        Value::from("C:\\ff\\ffmpeg.exe"),
    );
    let mut on_32 = with_path.clone();
    migrate_application_config(
        &mut on_32,
        &MigrationContext {
            is_64_bit: false,
            ..ctx()
        },
    );
    assert_eq!(
        at(
            &on_32,
            "DefaultTaskSettings.CaptureSettings.FFmpegOptions.OverrideCLIPath"
        ),
        &Value::Bool(true)
    );
    // A 64-bit OS keeps the stored flag
    migrate_application_config(&mut with_path, &ctx());
    assert_eq!(
        at(
            &with_path,
            "DefaultTaskSettings.CaptureSettings.FFmpegOptions.OverrideCLIPath"
        ),
        &Value::Bool(false)
    );
}

/// Covers: [F-SET-09]
#[test]
fn migration_15_0_1_resets_scrolling_capture_options_and_fixes_ffmpeg_sources() {
    // Ported: $TS workflows.test.ts "15.0.1: resets scrolling capture options and fixes FFmpeg sources"
    let mut dirty = config(Some("15.0.0"));
    let default_delay = at(
        &dirty,
        "DefaultTaskSettings.CaptureSettings.ScrollingCaptureOptions.StartDelay",
    )
    .clone();
    set(
        &mut dirty,
        "DefaultTaskSettings.CaptureSettings.ScrollingCaptureOptions.StartDelay",
        Value::from(9999_i64),
    );
    set(
        &mut dirty,
        "DefaultTaskSettings.CaptureSettings.FFmpegOptions.VideoSource",
        Value::from("GDI grab"),
    );
    set(
        &mut dirty,
        "DefaultTaskSettings.CaptureSettings.FFmpegOptions.AudioSource",
        Value::from("None"),
    );
    migrate_application_config(&mut dirty, &ctx());
    let capture = at(&dirty, "DefaultTaskSettings.CaptureSettings");
    assert_eq!(at(capture, "ScrollingCaptureOptions.StartDelay"), &default_delay);
    assert_eq!(at(capture, "FFmpegOptions.VideoSource").as_str(), Some("gdigrab"));
    assert_eq!(at(capture, "FFmpegOptions.AudioSource").as_str(), Some(""));
    // "none" (any case) as the video source means no source
    let mut options = default_value("FFmpegOptions").unwrap();
    set(&mut options, "VideoSource", Value::from("none"));
    fix_ffmpeg_sources(&mut options);
    assert_eq!(at(&options, "VideoSource").as_str(), Some(""));
}

/// Covers: [F-SET-09]
#[test]
fn migration_16_0_2_turns_check_pre_release_updates_into_the_update_channel() {
    // Ported: $TS workflows.test.ts "16.0.2: CheckPreReleaseUpdates becomes UpdateChannel"
    for (version, flag, expected) in [
        ("16.0.0", true, "PreRelease"),
        ("16.0.0", false, "Release"),
        ("17.0.0", true, "Release"),
    ] {
        let mut config = config(Some(version));
        set(&mut config, "CheckPreReleaseUpdates", Value::Bool(flag));
        migrate_application_config(&mut config, &ctx());
        assert_eq!(
            at(&config, "UpdateChannel").as_str(),
            Some(expected),
            "{version} {flag}"
        );
    }
}

/// Covers: [F-HK-07] [FS-02-11]
#[test]
fn clamps_hotkey_repeat_limit_to_at_least_200() {
    // Ported: $TS workflows.test.ts "clamps HotkeyRepeatLimit to at least 200"
    assert_eq!(clamp_hotkey_repeat_limit(50), 200);
    assert_eq!(clamp_hotkey_repeat_limit(200), 200);
    assert_eq!(clamp_hotkey_repeat_limit(500), 500);
    let mut config = config(Some("21.0.0"));
    set(&mut config, "HotkeyRepeatLimit", Value::from(10_i64));
    migrate_application_config(&mut config, &ctx());
    assert_eq!(at(&config, "HotkeyRepeatLimit").as_f64(), Some(200.0));
}

/// Covers: [F-SET-09]
#[test]
fn runs_the_disable_upload_strip_and_the_15_0_1_reset_on_every_workflow() {
    // Ported: $TS workflows.test.ts "runs the DisableUpload strip and 15.0.1 reset on every workflow"
    let mut hotkeys = json(
        r#"{"ApplicationVersion":"15.0.0","Hotkeys":[
            {"HotkeyInfo":{},"TaskSettings":{"AfterCaptureJob":"UploadImageToHost"}},
            {"HotkeyInfo":{},"TaskSettings":null}]}"#,
    );
    let second_before = at(&hotkeys, "Hotkeys").as_array().unwrap()[1].clone();
    migrate_hotkeys_config(
        &mut hotkeys,
        &MigrationContext {
            disable_upload: true,
            ..ctx()
        },
    );
    let items = at(&hotkeys, "Hotkeys").as_array().unwrap();
    assert_eq!(
        at(&items[0], "TaskSettings.AfterCaptureJob").as_str(),
        Some("None")
    );
    // A workflow without task settings has nothing to migrate
    assert_eq!(items[1], second_before);
}

// Edge cases required by convention §17.2: invalid input, boundaries, failure paths.

/// Covers: [F-SET-07]
#[test]
fn an_unknown_class_and_malformed_text_are_errors() {
    assert!(matches!(
        default_value("NoSuchClass"),
        Err(ConfigError::UnknownClass(_))
    ));
    assert!(matches!(
        decode_text("ApplicationConfig", "{"),
        Err(ConfigError::Json(_))
    ));
    // A top-level non-object is reported and replaced by the defaults
    let decoded = decode_text("ApplicationConfig", "[1]").unwrap();
    assert_eq!(
        decoded.issues,
        vec![Issue {
            path: String::new(),
            reason: Reason::NotAnObject
        }]
    );
    assert_eq!(decoded.value, application::create().unwrap());
}

/// Covers: [F-SET-07]
#[test]
fn list_items_of_the_wrong_type_are_dropped_and_reported_with_their_index() {
    let decoded = decode_text("ApplicationConfig", r#"{"HiddenTools":["a",5,"b"]}"#).unwrap();
    assert_eq!(at(&decoded.value, "HiddenTools"), &json(r#"["a","b"]"#));
    assert_eq!(
        decoded.issues,
        vec![Issue {
            path: "HiddenTools[1]".to_owned(),
            reason: Reason::WrongType
        }]
    );
}

/// Covers: [F-SET-07]
#[test]
fn an_integer_stored_for_a_float_key_is_written_with_a_fraction() {
    let decoded = decode_class("TaskSettingsGeneral", &json(r#"{"ToastWindowDuration": 5}"#)).unwrap();
    assert!(
        encode_text(&decoded.value)
            .unwrap()
            .contains("\"ToastWindowDuration\": 5.0")
    );
}

/// Covers: [F-SET-01]
#[test]
fn every_key_has_a_default_and_round_trips_alone() {
    // Generated per-key test (testing.md §6): each key of each class, one at a time
    for class in generated::CLASSES {
        let defaults = default_value(class.name).unwrap();
        let object = defaults.as_object().unwrap();
        // Every key without an opaque/number absent default is present with its declared default
        for field in class.fields {
            let stored = object.get(field.key);
            let must_exist = !matches!(field.default, Def::Absent)
                || !matches!(field.ty, Ty::Opaque | Ty::Bool | Ty::Int | Ty::Float);
            assert_eq!(stored.is_some(), must_exist, "{}.{}", class.name, field.key);
            // The key alone, read back, gives the default and no issue
            let Some(value) = stored else { continue };
            let mut single = sx_sharex_json::Object::new();
            single.insert(field.key, value.clone());
            let decoded = decode_class(class.name, &Value::Object(single)).unwrap();
            assert_eq!(decoded.issues, vec![], "{}.{}", class.name, field.key);
            assert_eq!(
                decoded.value.as_object().unwrap().get(field.key),
                Some(value),
                "{}.{}",
                class.name,
                field.key
            );
        }
    }
}

/// Covers: [F-SET-01]
#[test]
fn every_class_name_resolves_and_every_object_type_names_a_class() {
    // Every class of the table
    for class in generated::CLASSES {
        assert!(sx_config::class(class.name).is_some(), "{}", class.name);
        // Nested object types and enum types of every field exist in the tables
        for field in class.fields {
            check_type(&field.ty, class.name, field.key);
        }
    }
    assert!(class("ApplicationConfig").is_some());
    assert!(class("Nope").is_none());
}

/// Checks that the classes and enums a type names exist.
fn check_type(ty: &Ty, owner: &str, key: &str) {
    // Each type form names different things
    match ty {
        // A nested class must be in the table
        Ty::Object(name) => assert!(class(name).is_some(), "{owner}.{key}: class {name}"),
        // An enum must be in the table with parallel member and value lists
        Ty::Enum(name) | Ty::Flags(name) => {
            let def = sx_config::enum_def(name).unwrap();
            assert_eq!(def.members.len(), def.values.len(), "{name}");
        }
        // Collections check their element type
        Ty::List(inner) | Ty::Dict(inner) => check_type(inner, owner, key),
        Ty::Bool | Ty::Int | Ty::Float | Ty::Str | Ty::Opaque => {}
    }
}
