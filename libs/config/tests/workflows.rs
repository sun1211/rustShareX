//! Ported from: `$TS packages/core/test/workflows/workflows.test.ts`, describes "workflows" (5 cases) and "quick tasks"
//! (1 case) → 6 tests, plus the workflow fixtures and Rust-only edge cases. The "versions and migrations" describe of
//! the same file is in `application.rs` (R2-02).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{at, fixture_files, set, text_at};
use sx_config::platform::Platform;
use sx_config::task::create_task_settings;
use sx_config::workflows::{
    Binding, add_workflow, binding_of, cleanup_workflows, create_default_hotkeys_config,
    create_hotkeys_config, create_workflow, default_quick_task_presets, default_workflows,
    duplicate_workflow, find_workflow_by_description, format_input_key, hotkey_info_for, is_edited_workflow,
    is_quick_task_separator, is_quick_task_valid, move_workflow, quick_task_label, quick_task_tasks,
    remove_workflow, workflows_of,
};
use sx_config::{decode_class, decode_text, encode_text};
use sx_sharex_json::{Value, read_json};

/// The job names of a workflow list.
fn jobs(list: &[Value]) -> Vec<String> {
    list.iter()
        .map(|workflow| text_at(workflow, "TaskSettings.Job").to_owned())
        .collect()
}

/// Covers: [F-HK-10] [F-HK-01] [FS-03-09]
#[test]
fn creates_the_default_list_per_os_with_matching_bindings() {
    // Ported: $TS workflows.test.ts "creates the default list per OS with matching bindings"
    let win = default_workflows(Platform::Windows).unwrap();
    assert_eq!(
        jobs(&win),
        [
            "RectangleRegion",
            "PrintScreen",
            "ActiveWindow",
            "ScreenRecorder",
            "ScreenRecorderGIF"
        ]
    );
    assert_eq!(text_at(&win[0], "HotkeyInfo.Hotkey"), "PrintScreen, Control");
    // The binding of the first default is Ctrl+PrintScreen
    let binding = binding_of(win[0].as_object().unwrap().get("HotkeyInfo").unwrap());
    assert_eq!(binding.key, "PrintScreen");
    assert!(binding.ctrl && !binding.shift && !binding.alt && !binding.meta);
    // macOS has no PrtSc: X6 default Ctrl+Option+1 (Control, Alt)
    let mac = create_default_hotkeys_config(Platform::Macos).unwrap();
    assert_eq!(
        text_at(&workflows_of(&mac)[0], "HotkeyInfo.Hotkey"),
        "D1, Control, Alt"
    );
    // A plain HotkeysConfig has no workflows
    assert!(workflows_of(&create_hotkeys_config().unwrap()).is_empty());
}

/// Covers: [F-SET-02]
#[test]
fn round_trips_the_default_workflow_file() {
    // Ported: $TS workflows.test.ts "round-trips the default workflow file"
    let text = encode_text(&create_default_hotkeys_config(Platform::Windows).unwrap()).unwrap();
    let decoded = decode_text("HotkeysConfig", &text).unwrap();
    // Nothing was wrong in the file the encoder wrote, and writing it again gives the same text
    assert!(decoded.issues.is_empty(), "{:?}", decoded.issues);
    assert_eq!(encode_text(&decoded.value).unwrap(), text);
}

/// Covers: [F-HK-01] [FS-03-08]
#[test]
fn adds_duplicates_clearing_the_hotkey_moves_and_removes() {
    // Ported: $TS workflows.test.ts "adds, duplicates (clearing the hotkey), moves and removes"
    let list = default_workflows(Platform::Windows).unwrap();
    assert_eq!(
        add_workflow(&list, create_workflow("OCR", None).unwrap()).len(),
        6
    );
    let dup = duplicate_workflow(&list, 0);
    assert_eq!(dup.len(), 6);
    // The copy sits right after its source, keeps the settings and loses the hotkey
    assert_eq!(text_at(&dup[1], "HotkeyInfo.Hotkey"), "None");
    assert_eq!(text_at(&dup[1], "TaskSettings.Job"), "RectangleRegion");
    assert_eq!(
        jobs(&move_workflow(&list, 0, 2))[..3],
        ["PrintScreen", "ActiveWindow", "RectangleRegion"]
    );
    // Out-of-range moves and duplicates leave the list alone
    assert_eq!(move_workflow(&list, 0, 99), list);
    assert_eq!(remove_workflow(&list, 1).len(), 4);
    assert_eq!(duplicate_workflow(&list, 99), list);
}

/// Covers: [F-HK-12] [F-HK-13]
#[test]
fn finds_by_exact_case_sensitive_description() {
    // Ported: $TS workflows.test.ts "finds by exact case-sensitive description"
    // Original: ShareXCLIManager.cs:88,182 — exact, case-sensitive
    let mut workflow = create_workflow("OCR", None).unwrap();
    set(&mut workflow, "TaskSettings.Description", Value::from("My OCR"));
    let list = vec![workflow];
    let found = find_workflow_by_description(&list, "My OCR").unwrap();
    assert_eq!(text_at(found, "TaskSettings.Job"), "OCR");
    // A different case or a trailing space is a different description
    assert!(find_workflow_by_description(&list, "my ocr").is_none());
    assert!(find_workflow_by_description(&list, "My OCR ").is_none());
}

/// Covers: [F-HK-11]
#[test]
fn flags_edited_workflows() {
    // Ported: $TS workflows.test.ts "flags edited workflows"
    let mut workflow = create_workflow("OCR", None).unwrap();
    assert!(!is_edited_workflow(&workflow));
    set(&mut workflow, "TaskSettings.OverrideFTP", Value::Bool(true));
    assert!(is_edited_workflow(&workflow));
}

/// Covers: [F-SET-01]
#[test]
fn has_the_nine_original_presets_with_one_separator() {
    // Ported: $TS workflows.test.ts "has the nine original presets with one separator"
    // Original: QuickTaskInfo.DefaultPresets
    let presets = default_quick_task_presets().unwrap();
    assert_eq!(presets.len(), 9);
    assert_eq!(
        presets
            .iter()
            .filter(|preset| is_quick_task_separator(preset))
            .count(),
        1
    );
    assert!(is_quick_task_valid(&presets[0]));
    let tasks = quick_task_tasks(&presets[0]);
    assert_eq!(tasks.after_capture, ["SaveImageToFile", "UploadImageToHost"]);
    assert_eq!(tasks.after_upload, ["CopyURLToClipboard"]);
    assert_eq!(quick_task_label(&presets[0]), "Save, Upload, Copy URL");
}

// Edge cases required by convention §17.2.

/// Covers: [F-HK-01]
#[test]
fn bindings_parse_names_numbers_and_unknown_parts_and_format_in_enum_order() {
    // Text form: modifiers in any order, case-insensitive key name, canonical name written back
    let info = |hotkey: Value, win: bool| {
        let mut object = sx_sharex_json::Object::new();
        object.insert("Hotkey", hotkey);
        object.insert("Win", Value::Bool(win));
        Value::Object(object)
    };
    let parsed = binding_of(&info(Value::from("Alt, printscreen, Shift"), true));
    assert_eq!(
        parsed,
        Binding {
            key: "PrintScreen".to_owned(),
            ctrl: false,
            shift: true,
            alt: true,
            meta: true
        }
    );
    // Enum.ToString order: key code, then Shift, Control, Alt
    assert_eq!(format_input_key(&parsed), "PrintScreen, Shift, Alt");
    // Numeric form: low word is the key (44 = PrintScreen), high bits the modifiers (131072 = Control)
    let numeric = binding_of(&info(Value::from(131_072_i64 + 44), false));
    assert_eq!(numeric.key, "PrintScreen");
    assert!(numeric.ctrl);
    // Unknown names are ignored and an empty or None hotkey is no key at all
    assert_eq!(binding_of(&info(Value::from("Bogus, None"), false)).key, "");
    assert_eq!(format_input_key(&binding_of(&info(Value::Null, false))), "None");
    // A binding round-trips through the stored HotkeyInfo, the Win key travelling separately
    let stored = hotkey_info_for(&parsed);
    assert_eq!(text_at(&stored, "Hotkey"), "PrintScreen, Shift, Alt");
    assert_eq!(at(&stored, "Win").as_bool(), Some(true));
    assert_eq!(binding_of(&stored), parsed);
}

/// Covers: [F-HK-01]
#[test]
fn list_operations_keep_their_input_and_handle_empty_and_boundary_indexes() {
    let list = default_workflows(Platform::Linux).unwrap();
    let before = list.clone();
    // Moving to the same place or from a negative-like index is a no-op; the last index is valid
    assert_eq!(move_workflow(&list, 2, 2), list);
    assert_eq!(jobs(&move_workflow(&list, 4, 0))[0], "ScreenRecorderGIF");
    // Removing an unknown index changes nothing
    assert_eq!(remove_workflow(&list, 99), list);
    // Empty lists survive every operation
    assert!(duplicate_workflow(&[], 0).is_empty());
    assert!(move_workflow(&[], 0, 1).is_empty());
    assert!(remove_workflow(&[], 0).is_empty());
    assert_eq!(list, before);
}

/// Covers: [F-HK-11] [F-SET-12]
#[test]
fn a_workflow_without_task_settings_is_unedited_and_cleanup_leaves_it_alone() {
    // A null TaskSettings (as the migration case writes it) has nothing to override
    let mut workflow = create_workflow("OCR", None).unwrap();
    set(&mut workflow, "TaskSettings", Value::Null);
    assert!(!is_edited_workflow(&workflow));
    assert_eq!(cleanup_workflows(&[workflow.clone()]), vec![workflow]);
    // A workflow with owned sections keeps them on cleanup
    let mut owned = create_workflow("OCR", None).unwrap();
    set(
        &mut owned,
        "TaskSettings.UseDefaultCaptureSettings",
        Value::Bool(false),
    );
    let cleaned = cleanup_workflows(&[owned]);
    assert!(at(&cleaned[0], "TaskSettings.GeneralSettings").is_null());
    assert!(!at(&cleaned[0], "TaskSettings.CaptureSettings").is_null());
}

/// Covers: [F-HK-01]
#[test]
fn quick_task_labels_fall_back_to_the_task_names_and_unknown_names_are_ignored() {
    // The separator preset has no name and no task
    let presets = default_quick_task_presets().unwrap();
    let separator = presets
        .iter()
        .find(|preset| is_quick_task_separator(preset))
        .unwrap();
    assert_eq!(quick_task_label(separator), "");
    // A preset without a name is labelled with its after-capture tasks in flag order
    let unnamed = read_json(r#"{"AfterCaptureTasks":"UploadImageToHost, AnnotateImage, Bogus"}"#).unwrap();
    assert_eq!(quick_task_label(&unnamed), "AnnotateImage, UploadImageToHost");
    assert!(is_quick_task_valid(&unnamed));
    // A numeric mask is read as flags too (AnnotateImage 16 | SaveImageToFile 256)
    let numeric =
        read_json(r#"{"AfterCaptureTasks":272,"AfterUploadTasks":"CopyURLToClipboard, OpenURL"}"#).unwrap();
    assert_eq!(
        quick_task_tasks(&numeric).after_capture,
        ["AnnotateImage", "SaveImageToFile"]
    );
    assert_eq!(
        quick_task_tasks(&numeric).after_upload,
        ["CopyURLToClipboard", "OpenURL"]
    );
}

/// Covers: [F-SET-02] [F-HK-10]
#[test]
fn every_workflow_fixture_round_trips_and_the_default_files_match_the_defaults() {
    let files = fixture_files("workflows", ".json", "");
    assert!(files.len() >= 3, "workflow fixtures missing: {files:?}");
    // Every fixture of the folder, so a new file is tested without editing this test
    for path in files {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let text = std::fs::read_to_string(&path).unwrap();
        // read → write → read: equal values and no report
        let first = decode_text("HotkeysConfig", &text).unwrap();
        assert!(first.issues.is_empty(), "{name}: {:?}", first.issues);
        let written = encode_text(&first.value).unwrap();
        let again = decode_text("HotkeysConfig", &written).unwrap();
        assert_eq!(first.value, again.value, "{name}");
        // The two default-list fixtures carry exactly the per-OS defaults
        let platform = match name.as_str() {
            "ts-default-windows.json" => Some(Platform::Windows),
            "ts-default-macos.json" => Some(Platform::Macos),
            _ => None,
        };
        // Only the default-list fixtures are compared with the defaults
        if let Some(platform) = platform {
            let expected = default_workflows(platform).unwrap();
            let got = workflows_of(&first.value);
            assert_eq!(got.len(), expected.len(), "{name}");
            // Same job and hotkey per entry (the task sections are the defaults on both sides)
            for (got, expected) in got.iter().zip(&expected) {
                assert_eq!(
                    text_at(got, "TaskSettings.Job"),
                    text_at(expected, "TaskSettings.Job"),
                    "{name}"
                );
                assert_eq!(
                    text_at(got, "HotkeyInfo.Hotkey"),
                    text_at(expected, "HotkeyInfo.Hotkey"),
                    "{name}"
                );
            }
        }
    }
}

/// Covers: [F-SET-12]
#[test]
fn decoding_a_workflow_with_a_null_section_keeps_the_null() {
    // The cleanup output must survive a decode: a null section is "use the defaults", not a missing key
    let mut config = create_hotkeys_config().unwrap();
    let mut workflow = create_workflow("OCR", None).unwrap();
    set(&mut workflow, "TaskSettings", create_task_settings().unwrap());
    set(
        &mut config,
        "Hotkeys",
        Value::Array(cleanup_workflows(&[workflow])),
    );
    let decoded = decode_class("HotkeysConfig", &config).unwrap();
    assert!(decoded.issues.is_empty(), "{:?}", decoded.issues);
    assert!(at(&workflows_of(&decoded.value)[0], "TaskSettings.ToolsSettings").is_null());
}
