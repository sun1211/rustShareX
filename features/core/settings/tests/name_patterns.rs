//! The date-time default of the screenshot file names (deviation X17 of `docs/flow/README.md`).
//!
//! Spec: a screenshot is named by its date and time (`20261218143005123.png`: year, month, day, hour, minute, second and millisecond as one number, so two captures never share a name). The original's factory patterns
//! (`%ra{10}`, `%pn_%ra{10}`) are random letters; a value the user wrote is never replaced.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{Options, Rig, VERSION};
use serde_json::{Value, json};

const APP: &str = "/test/ShareX/ApplicationConfig.json";
const HOTKEYS: &str = "/test/ShareX/HotkeysConfig.json";
/// The date-time pattern: year, month, day, hour, minute, second and millisecond, digits only.
const DATE_TIME: &str = "%y%mo%d%h%mi%s%ms";

/// The two name patterns of the default task settings of the loaded document.
fn default_patterns(r: &Rig) -> (Value, Value) {
    let plain = serde_json::to_value(r.docs().application.to_plain()).unwrap();
    let upload = &plain["DefaultTaskSettings"]["UploadSettings"];
    (
        upload["NameFormatPattern"].clone(),
        upload["NameFormatPatternActiveWindow"].clone(),
    )
}

/// A rig whose main file is `document`.
fn rig_with_app(document: &Value) -> Rig {
    Rig::with(Options::default(), |p| {
        p.fs.write_atomic(std::path::Path::new(APP), document.to_string().as_bytes(), false)
            .unwrap();
    })
}

/// Covers: [F-SET-08][F-SET-01] a first run (no file) starts with date-time names for captures and window captures.
#[test]
fn a_first_run_names_screenshots_by_date_and_time() {
    let mut r = Rig::new();
    r.load();
    // Both patterns, plain and window capture, are the date-time pattern
    assert_eq!(default_patterns(&r), (json!(DATE_TIME), json!(DATE_TIME)));
}

/// Covers: [F-SET-08][F-SET-01] a file that still holds the original's factory patterns is upgraded on load, because
/// the original writes the factory values into every file and a default change alone would rename nothing.
#[test]
fn a_file_with_the_factory_patterns_is_upgraded_on_load() {
    let mut r = rig_with_app(&json!({
        "ApplicationVersion": VERSION,
        "DefaultTaskSettings": { "UploadSettings": {
            "NameFormatPattern": "%ra{10}",
            "NameFormatPatternActiveWindow": "%pn_%ra{10}"
        } }
    }));
    r.load();
    assert_eq!(default_patterns(&r), (json!(DATE_TIME), json!(DATE_TIME)));
}

/// Covers: [F-SET-08][F-SET-01] a pattern the user wrote is never replaced, whichever of the two it is.
#[test]
fn a_pattern_the_user_wrote_is_kept() {
    // The plain pattern is custom, the window pattern is still the factory one
    let mut r = rig_with_app(&json!({
        "ApplicationVersion": VERSION,
        "DefaultTaskSettings": { "UploadSettings": {
            "NameFormatPattern": "shot_%i",
            "NameFormatPatternActiveWindow": "%pn_%ra{10}"
        } }
    }));
    r.load();
    assert_eq!(default_patterns(&r), (json!("shot_%i"), json!(DATE_TIME)));
    // The other way round: only the window pattern is custom
    let mut r = rig_with_app(&json!({
        "ApplicationVersion": VERSION,
        "DefaultTaskSettings": { "UploadSettings": {
            "NameFormatPattern": "%ra{10}",
            "NameFormatPatternActiveWindow": "[%t]"
        } }
    }));
    r.load();
    assert_eq!(default_patterns(&r), (json!(DATE_TIME), json!("[%t]")));
}

/// Covers: [F-SET-08][F-HK-02] the task settings of every workflow (hotkey) follow the same rule, so a capture started
/// by a hotkey is named like one started from the menu.
#[test]
fn workflow_task_settings_follow_the_same_rule() {
    let mut r = Rig::new();
    // Two workflows: one with the factory patterns, one with a custom one
    r.put(
        HOTKEYS,
        &json!({
            "ApplicationVersion": VERSION,
            "Hotkeys": [
                { "TaskSettings": { "UploadSettings": {
                    "NameFormatPattern": "%ra{10}", "NameFormatPatternActiveWindow": "%pn_%ra{10}" } } },
                { "TaskSettings": { "UploadSettings": {
                    "NameFormatPattern": "mine_%i", "NameFormatPatternActiveWindow": "%pn_%ra{10}" } } }
            ]
        })
        .to_string(),
    );
    r.load();
    let plain = serde_json::to_value(r.docs().hotkeys.to_plain()).unwrap();
    let pattern =
        |index: usize, key: &str| plain["Hotkeys"][index]["TaskSettings"]["UploadSettings"][key].clone();
    // The factory workflow is upgraded, the custom one keeps its own plain pattern but its factory window pattern changes
    assert_eq!(pattern(0, "NameFormatPattern"), json!(DATE_TIME));
    assert_eq!(pattern(0, "NameFormatPatternActiveWindow"), json!(DATE_TIME));
    assert_eq!(pattern(1, "NameFormatPattern"), json!("mine_%i"));
    assert_eq!(pattern(1, "NameFormatPatternActiveWindow"), json!(DATE_TIME));
}
