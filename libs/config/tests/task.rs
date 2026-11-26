//! Ported from: `$TS packages/core/test/workflows/workflows.test.ts`, describe "effective task settings"
//! (6 cases → 6 tests; the two `it.each` tables are one test each, as port-count counts them), plus Rust-only edge
//! cases.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{at, json, object, set, text_at};
use sx_config::task::{
    DataType, apply_default_sections, cleanup_for_save, create_task_settings, destination_for_data_type,
    is_using_default_settings, resolve_effective_task_settings,
};
use sx_config::{decode_class, encode_text};
use sx_sharex_json::Value;

/// The application defaults of the `$TS` test: SaveImageToFile, ImageShack and a 9 s toast.
fn defaults() -> Value {
    // Start from a fresh TaskSettings and set the three test values
    let mut defaults = create_task_settings().unwrap();
    set(&mut defaults, "AfterCaptureJob", Value::from("SaveImageToFile"));
    set(&mut defaults, "ImageDestination", Value::from("ImageShack"));
    set(
        &mut defaults,
        "GeneralSettings.ToastWindowDuration",
        Value::from_f64(9.0),
    );
    defaults
}

/// Covers: [F-HK-02] [FS-03-01]
#[test]
fn returns_the_defaults_for_a_workflow_that_overrides_nothing_keeping_description_and_job() {
    // Ported: $TS workflows.test.ts "returns the defaults for a workflow that overrides nothing, keeping description and job"
    // Original: TaskSettings.GetSafeTaskSettings
    let mut workflow = create_task_settings().unwrap();
    set(&mut workflow, "Description", Value::from("Region"));
    set(&mut workflow, "Job", Value::from("RectangleRegion"));
    // A fresh workflow overrides nothing
    assert!(is_using_default_settings(&workflow));
    let effective = resolve_effective_task_settings(&workflow, &defaults());
    // Everything comes from the application defaults except the workflow's identity
    assert_eq!(text_at(&effective, "AfterCaptureJob"), "SaveImageToFile");
    assert_eq!(text_at(&effective, "Description"), "Region");
    assert_eq!(text_at(&effective, "Job"), "RectangleRegion");
    assert_eq!(
        at(&effective, "GeneralSettings.ToastWindowDuration").as_f64(),
        Some(9.0)
    );
}

/// Covers: [F-HK-02] [FS-03-01]
#[test]
fn each_use_default_flag_of_a_scalar_group_switches_on_and_off() {
    // Ported: $TS workflows.test.ts it.each "%s on/off" over the three scalar groups (one Rust test for the table)
    // Original: TaskSettings.SetDefaultSettings, one case per UseDefault* flag
    const CASES: &[(&str, &str, &str, &str)] = &[
        (
            "UseDefaultAfterCaptureJob",
            "AfterCaptureJob",
            "CopyFileToClipboard",
            "SaveImageToFile",
        ),
        (
            "UseDefaultAfterUploadJob",
            "AfterUploadJob",
            "OpenURL",
            "CopyURLToClipboard",
        ),
        (
            "UseDefaultDestinations",
            "ImageDestination",
            "Flickr",
            "ImageShack",
        ),
    ];
    // One row per flag; the flag name is in every assertion message
    for (flag, key, own, from_defaults) in CASES {
        let mut base = create_task_settings().unwrap();
        set(&mut base, key, Value::from(*own));
        let mut defaults_for = create_task_settings().unwrap();
        set(&mut defaults_for, key, Value::from(*from_defaults));
        // The flag on takes the application's value
        let mut on = base.clone();
        set(&mut on, flag, Value::Bool(true));
        set(&mut on, "OverrideFTP", Value::Bool(true));
        assert_eq!(
            text_at(&apply_default_sections(&on, &defaults_for), key),
            *from_defaults,
            "{flag} on"
        );
        // The flag off keeps the workflow's own value
        let mut off = base.clone();
        set(&mut off, flag, Value::Bool(false));
        set(&mut off, "OverrideFTP", Value::Bool(true));
        assert_eq!(
            text_at(&apply_default_sections(&off, &defaults_for), key),
            *own,
            "{flag} off"
        );
    }
}

/// Covers: [F-HK-02] [FS-03-01]
#[test]
fn each_use_default_flag_of_a_section_group_switches_on_and_off() {
    // Ported: $TS workflows.test.ts it.each "%s on/off" over the seven sections (one Rust test for the table)
    const CASES: &[(&str, &str)] = &[
        ("UseDefaultGeneralSettings", "GeneralSettings"),
        ("UseDefaultImageSettings", "ImageSettings"),
        ("UseDefaultCaptureSettings", "CaptureSettings"),
        ("UseDefaultUploadSettings", "UploadSettings"),
        ("UseDefaultToolsSettings", "ToolsSettings"),
        ("UseDefaultAdvancedSettings", "AdvancedSettings"),
        ("UseDefaultActions", "ExternalPrograms"),
    ];
    let marker = object(vec![("marker", Value::Bool(true))]);
    // One row per flag; the flag name is in every assertion message
    for (flag, section) in CASES {
        let own = create_task_settings().unwrap();
        let mut def = create_task_settings().unwrap();
        set(&mut def, section, marker.clone());
        // The flag on takes the application's section
        let mut on = own.clone();
        set(&mut on, flag, Value::Bool(true));
        set(&mut on, "WatchFolderEnabled", Value::Bool(true));
        assert_eq!(
            at(&apply_default_sections(&on, &def), section),
            &marker,
            "{flag} on"
        );
        // The flag off keeps the workflow's own section
        let mut off = own.clone();
        set(&mut off, flag, Value::Bool(false));
        set(&mut off, "WatchFolderEnabled", Value::Bool(true));
        assert_ne!(
            at(&apply_default_sections(&off, &def), section),
            &marker,
            "{flag} off"
        );
    }
}

/// Covers: [F-HK-02]
#[test]
fn copies_deeply_so_edits_never_leak_back_into_the_defaults() {
    // Ported: $TS workflows.test.ts "copies deeply so edits never leak back into the defaults"
    let defaults = defaults();
    let mut workflow = create_task_settings().unwrap();
    set(&mut workflow, "UseDefaultActions", Value::Bool(false));
    set(&mut workflow, "OverrideFTP", Value::Bool(true));
    let mut effective = resolve_effective_task_settings(&workflow, &defaults);
    // Edit the effective copy's inner section; the defaults must not notice
    set(
        &mut effective,
        "GeneralSettings.ToastWindowDuration",
        Value::from_f64(1.0),
    );
    assert_eq!(
        at(&defaults, "GeneralSettings.ToastWindowDuration").as_f64(),
        Some(9.0)
    );
    assert_eq!(
        at(&workflow, "GeneralSettings.ToastWindowDuration").as_f64(),
        Some(3.0)
    );
}

/// Covers: [F-SET-12] [FS-02-04]
#[test]
fn drops_default_using_sections_when_saving_and_writes_them_as_null() {
    // Ported: $TS workflows.test.ts "drops default-using sections when saving and writes them as null"
    // Original: TaskSettings.Cleanup
    let mut task = create_task_settings().unwrap();
    set(&mut task, "UseDefaultCaptureSettings", Value::Bool(false));
    let cleaned = cleanup_for_save(&task);
    // Default-using sections are nulled, the owned one stays
    assert!(at(&cleaned, "GeneralSettings").is_null());
    assert!(!at(&cleaned, "CaptureSettings").is_null());
    // Written, the nulled section is an explicit null and reads back as null
    let mut config = json(r#"{"Hotkeys":[]}"#);
    set(
        &mut config,
        "Hotkeys",
        Value::Array(vec![object(vec![("TaskSettings", cleaned)])]),
    );
    let text = encode_text(&decode_class("HotkeysConfig", &config).unwrap().value).unwrap();
    assert!(text.contains("\"GeneralSettings\": null"), "{text}");
    let back = decode_class("HotkeysConfig", &sx_sharex_json::read_json(&text).unwrap()).unwrap();
    assert!(
        at(
            &back
                .value
                .as_object()
                .unwrap()
                .get("Hotkeys")
                .unwrap()
                .as_array()
                .unwrap()[0],
            "TaskSettings.GeneralSettings"
        )
        .is_null()
    );
}

/// Covers: [F-HK-02]
#[test]
fn picks_the_file_destination_by_data_type() {
    // Ported: $TS workflows.test.ts "picks the file destination by data type"
    // Original: TaskSettings.GetFileDestinationByDataType
    let mut task = create_task_settings().unwrap();
    set(&mut task, "ImageFileDestination", Value::from("A"));
    set(&mut task, "TextFileDestination", Value::from("B"));
    set(&mut task, "FileDestination", Value::from("C"));
    assert_eq!(destination_for_data_type(&task, DataType::Image), Some("A"));
    assert_eq!(destination_for_data_type(&task, DataType::Text), Some("B"));
    assert_eq!(destination_for_data_type(&task, DataType::File), Some("C"));
}

// Edge cases required by convention §17.2: each override alone breaks "uses the defaults", a missing flag is the
// schema default, and the inputs are never changed.

/// Covers: [F-HK-02]
#[test]
fn every_override_alone_makes_a_workflow_edited() {
    // The six switches that must be on and the four that must be off, one at a time
    const OFF: &[&str] = &[
        "UseDefaultAfterCaptureJob",
        "UseDefaultAfterUploadJob",
        "UseDefaultDestinations",
        "UseDefaultGeneralSettings",
        "UseDefaultImageSettings",
        "UseDefaultCaptureSettings",
        "UseDefaultUploadSettings",
        "UseDefaultActions",
        "UseDefaultToolsSettings",
        "UseDefaultAdvancedSettings",
    ];
    const ON: &[&str] = &[
        "OverrideFTP",
        "OverrideCustomUploader",
        "OverrideScreenshotsFolder",
        "WatchFolderEnabled",
    ];
    // Turning a UseDefault flag off is an override
    for key in OFF {
        let mut task = create_task_settings().unwrap();
        set(&mut task, key, Value::Bool(false));
        assert!(!is_using_default_settings(&task), "{key} off");
    }
    // Turning an Override/Watch flag on is an override
    for key in ON {
        let mut task = create_task_settings().unwrap();
        set(&mut task, key, Value::Bool(true));
        assert!(!is_using_default_settings(&task), "{key} on");
    }
}

/// Covers: [F-HK-02]
#[test]
fn a_missing_flag_counts_as_its_schema_default_and_inputs_stay_unchanged() {
    // An empty object: every flag is missing, so every UseDefault flag is true and every Override flag false
    let empty = json("{}");
    assert!(is_using_default_settings(&empty));
    // The effective settings of a workflow never change their inputs
    let defaults = defaults();
    let workflow = create_task_settings().unwrap();
    let (workflow_before, defaults_before) = (workflow.clone(), defaults.clone());
    let _ = resolve_effective_task_settings(&workflow, &defaults);
    assert_eq!(workflow, workflow_before);
    assert_eq!(defaults, defaults_before);
}
