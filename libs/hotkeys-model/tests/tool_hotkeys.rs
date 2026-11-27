//! Ported from the toolbar-hotkey cases of `$TS packages/core/test/editor/editor-core.test.ts`
//! (`[F-ED-30] toolbar hotkeys`: parse/format/normalize/matches and `[FS-14-07]` validation).
// Test helpers panic on purpose: a panic is the failure report.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]
use sx_hotkeys_model::{
    HotkeyIssue, HotkeyModifiers, NO_MODIFIERS, ParsedHotkey, ToolHotkeyItem, format_hotkey, hotkey_matches,
    normalize_hotkey, parse_hotkey, validate_toolbar_hotkeys,
};

const CTRL: HotkeyModifiers = HotkeyModifiers {
    ctrl: true,
    ..NO_MODIFIERS
};

fn item(id: &str, hotkey: &str, editable: bool) -> ToolHotkeyItem {
    ToolHotkeyItem {
        id: id.to_owned(),
        hotkey: hotkey.to_owned(),
        is_hotkey_editable: editable,
    }
}

/// Covers: [F-ED-30]
/// Ports: R3-16 editor-core#45
#[test]
fn parses_formats_and_normalizes_ctrl_shift_alt_win_meta_plus_key() {
    // Parse: modifiers, canonical key casing, unknown modifier
    assert_eq!(
        parse_hotkey(Some("Ctrl+Shift+Z")),
        Some(ParsedHotkey {
            key: "Z".to_owned(),
            modifiers: HotkeyModifiers {
                ctrl: true,
                shift: true,
                alt: false,
                meta: false
            }
        })
    );
    assert_eq!(
        parse_hotkey(Some("control + alt + f5")).map(|p| p.key),
        Some("F5".to_owned())
    );
    assert_eq!(parse_hotkey(Some("Win+A")).map(|p| p.modifiers.meta), Some(true));
    assert_eq!(parse_hotkey(Some("Hyper+A")), None);
    assert_eq!(parse_hotkey(Some("Ctrl+")), None);
    assert_eq!(parse_hotkey(Some("Ctrl+Banana")), None);
    assert_eq!(parse_hotkey(Some("")), None);
    let all = HotkeyModifiers {
        ctrl: true,
        shift: true,
        alt: true,
        meta: true,
    };
    assert_eq!(format_hotkey("Z", &all), "Ctrl+Shift+Alt+Meta+Z");
    // Normalizing gives canonical text; unparseable text is only trimmed
    assert_eq!(normalize_hotkey("shift+ctrl+d1"), "Ctrl+Shift+D1");
    assert_eq!(normalize_hotkey(" nonsense "), "nonsense");
    // Matching needs the same key and exactly the same modifiers
    assert!(hotkey_matches(Some("Ctrl+Z"), "Z", &CTRL));
    assert!(!hotkey_matches(Some("Ctrl+Z"), "Z", &NO_MODIFIERS));
    assert!(hotkey_matches(Some("Enter"), "Return", &NO_MODIFIERS));
}

/// Covers: [F-ED-30] [FS-14-07]
/// Ports: R3-16 editor-core#47
#[test]
fn rejects_invalid_and_duplicate_hotkeys_when_a_toolbar_is_saved() {
    // The default toolbar: Rectangle R, Ellipse E, Line L, Arrow A, plus File without a hotkey
    let clean = vec![
        item("File", "", false),
        item("Rectangle", "R", true),
        item("Ellipse", "E", true),
        item("Line", "L", true),
        item("Arrow", "A", true),
    ];
    assert_eq!(validate_toolbar_hotkeys(&clean), []);
    let edited = vec![
        item("File", "", false),
        item("Rectangle", "R", true),
        item("Ellipse", "R", true),
        item("Line", "Ctrl+", true),
        item("Arrow", "", true),
    ];
    assert_eq!(
        validate_toolbar_hotkeys(&edited),
        [
            HotkeyIssue::Duplicate {
                id: "Ellipse".to_owned(),
                other_id: "Rectangle".to_owned(),
                hotkey: "R".to_owned()
            },
            HotkeyIssue::Invalid {
                id: "Line".to_owned(),
                hotkey: "Ctrl+".to_owned()
            },
        ]
    );
    // Enter and Return are the same key
    let enter = vec![item("Select", "Enter", true), item("Text", "Return", true)];
    let issues = validate_toolbar_hotkeys(&enter);
    assert_eq!(issues.len(), 1);
    assert!(matches!(issues[0], HotkeyIssue::Duplicate { .. }));
}

// Edge cases required by convention §17.2

/// Covers: [F-ED-30]
#[test]
fn blank_boundary_and_odd_hotkey_text() {
    // Empty and blank text have no hotkey
    assert_eq!(parse_hotkey(None), None);
    assert_eq!(parse_hotkey(Some("   ")), None);
    assert_eq!(parse_hotkey(Some("+")), None);
    // A lone key, the longest modifier chain and doubled modifiers still parse
    assert_eq!(parse_hotkey(Some("f24")).map(|p| p.key), Some("F24".to_owned()));
    assert_eq!(parse_hotkey(Some("F25")), None);
    assert_eq!(
        parse_hotkey(Some("Ctrl+Ctrl+Meta+Alt+Shift+Tab")).map(|p| p.modifiers),
        Some(HotkeyModifiers {
            ctrl: true,
            shift: true,
            alt: true,
            meta: true
        })
    );
    // A modifier as the last part is a key lookup, not a modifier
    assert_eq!(parse_hotkey(Some("Ctrl+Shift")), None);
    // Canonical casing comes from the key list
    assert_eq!(normalize_hotkey("ctrl+oemplus"), "Ctrl+OemPlus");
    // matches: no hotkey never matches, a different modifier set never matches
    assert!(!hotkey_matches(None, "Z", &NO_MODIFIERS));
    assert!(!hotkey_matches(Some("Z"), "Z", &CTRL));
    assert!(!hotkey_matches(Some("Z"), "Y", &NO_MODIFIERS));
}

/// Covers: [F-ED-30] [FS-14-07]
#[test]
fn validation_skips_uneditable_items_and_compares_canonical_forms() {
    let items = vec![
        // Not editable: even a duplicate text is skipped
        item("File", "R", false),
        item("Rectangle", "R", true),
        // Same key spelled differently: the canonical forms match
        item("Ellipse", "  r ", true),
        item("Line", "ctrl+shift+q", true),
        item("Arrow", "Shift+Ctrl+Q", true),
        item("Text", "Hyper+T", true),
    ];
    assert_eq!(
        validate_toolbar_hotkeys(&items),
        [
            HotkeyIssue::Duplicate {
                id: "Ellipse".to_owned(),
                other_id: "Rectangle".to_owned(),
                hotkey: "R".to_owned()
            },
            HotkeyIssue::Duplicate {
                id: "Arrow".to_owned(),
                other_id: "Line".to_owned(),
                hotkey: "Ctrl+Shift+Q".to_owned()
            },
            HotkeyIssue::Invalid {
                id: "Text".to_owned(),
                hotkey: "Hyper+T".to_owned()
            },
        ]
    );
    assert_eq!(validate_toolbar_hotkeys(&[]), []);
}
