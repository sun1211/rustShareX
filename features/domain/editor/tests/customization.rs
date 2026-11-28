//! Toolbar customisation draft. Ported from `$TS packages/ui-dom/test/editor-toolbars.test.tsx` ("toolbar customization").
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use sx_editor_core::{create_default_toolbar, create_toolbar_from_options};
use sx_feature_editor::customization::Draft;
use sx_feature_editor::keys::KeyEvent;
use sx_kernel::i18n::{I18n, KERNEL_EN};

fn i18n() -> I18n {
    let mut i18n = I18n::new();
    i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
    i18n.add_resource("en", "editor", sx_feature_editor::EDITOR_EN)
        .unwrap();
    i18n
}

/// A press of `code` with no modifiers.
fn press(code: &str) -> KeyEvent<'_> {
    KeyEvent {
        code,
        ctrl: false,
        shift: false,
        alt: false,
        meta: false,
    }
}

fn hotkey(draft: &Draft, id: &str) -> String {
    draft.items().iter().find(|i| i.id == id).unwrap().hotkey.clone()
}

/// Covers: [F-ED-30][S-ED-08] hide, regroup and re-hotkey items; a duplicate blocks Save; Reset restores the defaults
#[test]
fn hide_hotkey_duplicate_move_save_and_reset() {
    let mut draft = Draft::new(create_toolbar_from_options(None));
    draft.toggle_visible("Ellipse");
    // R in Line's box is Rectangle's hotkey: the first problem names both
    draft.record_hotkey("Line", &press("KeyR"), false);
    assert_eq!(
        draft.error_text(&i18n()).as_deref(),
        Some("Line and Rectangle use the same hotkey (R).")
    );
    assert!(!draft.can_save());
    // A lone modifier waits; Ctrl+L is recorded and the error goes away
    draft.record_hotkey(
        "Line",
        &KeyEvent {
            ctrl: true,
            ..press("ControlLeft")
        },
        false,
    );
    assert_eq!(hotkey(&draft, "Line"), "R");
    draft.record_hotkey(
        "Line",
        &KeyEvent {
            ctrl: true,
            ..press("KeyL")
        },
        false,
    );
    assert_eq!(
        (hotkey(&draft, "Line").as_str(), draft.error_text(&i18n())),
        ("Ctrl+L", None)
    );
    // Backspace clears a box
    draft.record_hotkey("Arrow", &press("Backspace"), false);
    assert_eq!(hotkey(&draft, "Arrow"), "");
    // The File item cannot be hidden
    draft.toggle_visible("File");
    assert!(draft.items()[0].is_visible);
    // Moving Select down puts Rectangle before it; moving past an end does nothing
    draft.move_item(1, 1);
    let saved = draft.save();
    assert!(!saved.iter().find(|i| i.id == "Ellipse").unwrap().is_visible);
    let order = |id: &str| saved.iter().position(|i| i.id == id).unwrap();
    assert!(order("Rectangle") < order("Select"));
    draft.move_item(0, -1);
    assert_eq!(draft.items()[0].id, "File");
    // Reset brings every default back
    draft.reset();
    assert_eq!(draft.items(), create_default_toolbar().as_slice());
}

/// Covers: [F-ED-30][S-ED-08] a stored invalid hotkey names its item and blocks OK
#[test]
fn stored_invalid_hotkey_blocks_save() {
    let items = create_default_toolbar()
        .into_iter()
        .map(|mut i| {
            // The hand-edited value
            if i.id == "Line" {
                i.hotkey = "Ctrl+".to_owned();
            }
            i
        })
        .collect();
    let draft = Draft::new(items);
    assert_eq!(
        draft.error_text(&i18n()).as_deref(),
        Some("Invalid hotkey for Line. Use formats like R, Ctrl+R, or Ctrl+Shift+R.")
    );
    assert!(!draft.can_save());
}

/// Covers: [F-ED-30][S-ED-08] ⌘ is recorded as Ctrl on macOS; begin-group toggles; the editable flags decide the hotkey box
#[test]
fn mac_command_records_as_ctrl_and_group_toggles() {
    // An item whose hotkey is fixed ignores a press
    let items = create_default_toolbar()
        .into_iter()
        .map(|mut i| {
            // Fixed hotkey for this one
            if i.id == "Background" {
                i.is_hotkey_editable = false;
            }
            i
        })
        .collect();
    let mut draft = Draft::new(items);
    draft.record_hotkey(
        "Blur",
        &KeyEvent {
            meta: true,
            ..press("KeyB")
        },
        true,
    );
    assert_eq!(hotkey(&draft, "Blur"), "Ctrl+B");
    let before = hotkey(&draft, "Background");
    draft.record_hotkey("Background", &press("KeyZ"), false);
    assert_eq!(hotkey(&draft, "Background"), before);
    let was = draft
        .items()
        .iter()
        .find(|i| i.id == "Ellipse")
        .unwrap()
        .begin_group;
    draft.toggle_group("Ellipse");
    assert_ne!(
        draft
            .items()
            .iter()
            .find(|i| i.id == "Ellipse")
            .unwrap()
            .begin_group,
        was
    );
}
