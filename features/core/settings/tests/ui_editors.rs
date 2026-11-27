//! The editors of the settings window that are more than one box: thumbnail size, clipboard formats and the
//! integrations list. Ported from `$TS packages/ui-dom/test/settings.test.tsx` and `integrations-editor.test.tsx`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg(feature = "ui")]

use serde_json::json;
use sx_feature_settings::ui::editors::{
    FormatsEditor, IntegrationState, formats, insert_variable, state_note, thumbnail_size, with_height,
    with_width,
};
use sx_sharex_json::read_json;

/// A config read from JSON text.
fn config(text: &str) -> sx_sharex_json::Value {
    read_json(text).unwrap()
}

/// Ported: "thumbnail size edits both sides and Reset restores 200 × 150"
/// Covers: [F-UI-18][F-SET-14]
#[test]
fn thumbnail_size_edits_both_sides_and_reset_restores_the_default() {
    // 1. Unset reads as the original's default size
    let unset = config("{}");
    assert_eq!(thumbnail_size(&unset), (200, 150));
    // 2. A width edit keeps the height
    assert_eq!(with_width(&unset, 300), json!({ "Width": 300, "Height": 150 }));
    // 3. A height edit keeps the width of the stored size
    let stored = config(r#"{"ThumbnailSize":{"Width":80,"Height":60}}"#);
    assert_eq!(with_height(&stored, 90), json!({ "Width": 80, "Height": 90 }));
}

/// Ported: "inserting a variable appends it to the format text"
/// Covers: [F-UI-18][F-SET-14]
#[test]
fn inserting_a_variable_appends_it_to_the_format_text() {
    assert_eq!(insert_variable("[$url](", "$filename"), "[$url]($filename");
}

/// Ported: "clipboard formats: add through the overlay with a variable, edit, and remove"
/// Covers: [F-UI-18][F-SET-14]
#[test]
fn clipboard_formats_add_with_a_variable_edit_and_remove() {
    let mut editor = FormatsEditor::default();
    let empty = config("{}");
    // 1. Edit and Remove need a selection
    assert!(!editor.can_edit_or_remove(&empty));
    // 2. Add: a description, then the format with a variable inserted
    editor.begin_add();
    editor.set_description("Link");
    editor.insert("$url");
    let added = editor.save(&empty).unwrap();
    assert_eq!(added, json!([{ "Description": "Link", "Format": "$url" }]));
    // 3. Edit the selected row: Cancel keeps it, Save changes it
    let one = config(r#"{"ClipboardContentFormats":[{"Description":"Link","Format":"$url"}]}"#);
    editor.select(0);
    assert!(editor.can_edit_or_remove(&one));
    editor.begin_edit(&one);
    editor.set_description("Short link");
    editor.cancel();
    assert!(editor.save(&one).is_none());
    editor.begin_edit(&one);
    editor.set_description("Short link");
    assert_eq!(
        editor.save(&one).unwrap(),
        json!([{ "Description": "Short link", "Format": "$url" }])
    );
    // 4. Remove the selected row
    editor.select(0);
    assert_eq!(editor.remove(&one).unwrap(), json!([]));
    assert_eq!(formats(&one).len(), 1);
}

/// Ported: "the state notes cover only the states that need one"
/// Covers: [F-INT-05][FS-18-05]
#[test]
fn the_state_notes_cover_only_the_states_that_need_one() {
    // 1. Plain states have no note
    for state in [
        IntegrationState::Enabled,
        IntegrationState::Disabled,
        IntegrationState::Unsupported,
    ] {
        assert_eq!(state_note(state), None, "{state:?}");
    }
    // 2. Policy and user locks say why
    assert_eq!(
        state_note(IntegrationState::EnabledByPolicy),
        Some("set-int-enabled-by-policy")
    );
    assert_eq!(
        state_note(IntegrationState::DisabledByPolicy),
        Some("set-int-disabled-by-policy")
    );
    assert_eq!(
        state_note(IntegrationState::DisabledByUser),
        Some("set-int-disabled-by-user")
    );
}
