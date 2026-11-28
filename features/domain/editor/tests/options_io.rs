//! The editor's tool options and their settings keys: what changed is written, what is saved seeds the next editor.
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use sx_editor_core::ImageEditorOptions;
use sx_feature_editor::options_io::{changes, from_settings};

/// Covers: [F-ED-09] only an option that moved is written, under its settings key
#[test]
fn only_a_changed_option_is_written_under_its_settings_key() {
    let before = ImageEditorOptions::default();
    // Nothing differs: nothing is written
    assert!(changes(&before, &before).is_empty());
    let mut after = before.clone();
    after.thickness = before.thickness + 3.0;
    after.shadow = !before.shadow;
    // The two moved options come out with their keys and new values
    let written = changes(&before, &after);
    assert_eq!(
        written,
        vec![
            ("Thickness", json!(before.thickness + 3.0)),
            ("Shadow", json!(!before.shadow))
        ]
    );
}

/// Covers: [F-ED-09] saved options seed a new editor; a missing key or a value of the wrong type keeps the base
#[test]
fn saved_options_seed_a_new_editor_and_junk_keeps_the_base() {
    let base = ImageEditorOptions::default();
    let saved = json!({ "Thickness": 9.0, "BorderColorHex": "#112233", "Shadow": "yes" });
    let seeded = from_settings(&base, &saved);
    // Valid keys are copied over the base
    assert_eq!(seeded.thickness, 9.0);
    assert_eq!(seeded.border_color_hex, "#112233");
    // A wrong type and a missing key leave the base value
    assert_eq!(seeded.shadow, base.shadow);
    assert_eq!(seeded.corner_radius, base.corner_radius);
}
