//! Ported from `$TS packages/core/test/hotkeys/recorder.test.ts` (5 cases).
// Test helpers panic on purpose: a panic is the failure report.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]
use sx_hotkeys_model::{
    HotkeyBinding, HotkeyModifiers, RecorderKeyEvent, RecorderResult, input_key_from_code, record_hotkey,
};

/// A key press with the given modifiers: c = Ctrl, s = Shift, a = Alt, m = Meta.
fn press(code: &str, mods: &str) -> RecorderKeyEvent {
    RecorderKeyEvent {
        code: code.to_owned(),
        ctrl: mods.contains('c'),
        shift: mods.contains('s'),
        alt: mods.contains('a'),
        meta: mods.contains('m'),
    }
}

fn binding(key: &str, mods: &str) -> HotkeyBinding {
    HotkeyBinding::new(
        key,
        HotkeyModifiers {
            ctrl: mods.contains('c'),
            shift: mods.contains('s'),
            alt: mods.contains('a'),
            meta: mods.contains('m'),
        },
    )
}

/// Covers: [F-HK-08] [FS-03-05]
#[test]
fn maps_dom_codes_to_the_originals_key_names() {
    let codes = [
        "KeyA",
        "KeyZ",
        "Digit1",
        "Numpad3",
        "F5",
        "F24",
        "PrintScreen",
        "Enter",
        "ArrowLeft",
        "Backquote",
        "Slash",
        "ScrollLock",
    ];
    let names: Vec<Option<String>> = codes.iter().map(|c| input_key_from_code(c)).collect();
    let expected = [
        "A",
        "Z",
        "D1",
        "NumPad3",
        "F5",
        "F24",
        "PrintScreen",
        "Return",
        "Left",
        "Oemtilde",
        "OemQuestion",
        "Scroll",
    ];
    assert_eq!(names, expected.map(|n| Some(n.to_owned())), "{codes:?}");
    // Keys without an InputKey name are not bindable
    for code in ["F25", "MediaPlayPause", "Unknown", "IntlRo"] {
        assert_eq!(input_key_from_code(code), None, "{code}");
    }
}

/// Covers: [F-HK-08] [FS-03-05]
#[test]
fn a_key_with_modifiers_is_a_complete_binding() {
    assert_eq!(
        record_hotkey(&press("PrintScreen", "cs")),
        RecorderResult::Binding(binding("PrintScreen", "cs"))
    );
    assert_eq!(
        record_hotkey(&press("KeyD", "am")),
        RecorderResult::Binding(binding("D", "am"))
    );
}

/// Covers: [F-HK-08] [FS-03-05]
#[test]
fn esc_alone_clears_and_ctrl_esc_is_a_hotkey() {
    assert_eq!(record_hotkey(&press("Escape", "")), RecorderResult::Clear);
    assert!(matches!(
        record_hotkey(&press("Escape", "c")),
        RecorderResult::Binding(_)
    ));
}

/// Covers: [F-HK-08] [FS-03-05]
#[test]
fn ctrl_shift_and_alt_alone_keep_waiting_and_the_windows_key_records_the_modifier_only() {
    // Modifier keys alone wait for the main key
    for code in ["ControlLeft", "ShiftRight", "AltLeft"] {
        assert_eq!(
            record_hotkey(&press(code, "c")),
            RecorderResult::Ignored,
            "{code}"
        );
    }
    assert_eq!(
        record_hotkey(&press("MetaLeft", "m")),
        RecorderResult::ModifierOnly(binding("", "m"))
    );
    assert!(matches!(
        record_hotkey(&press("OSRight", "m")),
        RecorderResult::ModifierOnly(_)
    ));
}

/// Covers: [F-HK-08] [FS-03-05]
#[test]
fn keys_the_original_cannot_bind_are_ignored() {
    assert_eq!(
        record_hotkey(&press("MediaPlayPause", "")),
        RecorderResult::Ignored
    );
}

// Edge cases required by convention §17.2

/// Covers: [F-HK-08]
#[test]
fn empty_and_boundary_codes_are_handled() {
    // Empty code: nothing to bind
    assert_eq!(record_hotkey(&press("", "")), RecorderResult::Ignored);
    assert_eq!(input_key_from_code(""), None);
    // Boundary: F1 and F24 bind, F0, F25 and zero-padded F01 do not
    for (code, expected) in [
        ("F1", true),
        ("F24", true),
        ("F0", false),
        ("F25", false),
        ("F01", false),
    ] {
        assert_eq!(input_key_from_code(code).is_some(), expected, "{code}");
    }
    // Digit, key and numpad families accept exactly one character
    assert_eq!(input_key_from_code("KeyAB"), None);
    assert_eq!(input_key_from_code("Keya"), None);
    assert_eq!(input_key_from_code("Digit10"), None);
    assert_eq!(input_key_from_code("Numpad"), None);
    // Shift+Esc is a hotkey, not a clear
    assert!(matches!(
        record_hotkey(&press("Escape", "s")),
        RecorderResult::Binding(_)
    ));
}

/// Covers: [F-HK-08]
#[test]
fn every_bindable_code_yields_a_key_in_the_original_table() {
    // Every recorded binding must name a key the original's InputKey table has
    let mut codes: Vec<String> = [
        "Enter",
        "Backspace",
        "Space",
        "Tab",
        "Delete",
        "Insert",
        "Home",
        "End",
    ]
    .map(str::to_owned)
    .to_vec();
    codes.extend((0..10).map(|d| format!("Digit{d}")));
    codes.extend((0..10).map(|d| format!("Numpad{d}")));
    codes.extend((b'A'..=b'Z').map(|c| format!("Key{}", char::from(c))));
    codes.extend((1..=24).map(|n| format!("F{n}")));
    // Every bindable code must record a key the original table knows
    for code in codes {
        // Anything but a binding is a failure
        let RecorderResult::Binding(b) = record_hotkey(&press(&code, "c")) else {
            panic!("{code} did not record");
        };
        assert!(
            sx_hotkeys_model::key_code_of(&b.key).is_some(),
            "{code} → {}",
            b.key
        );
    }
}
