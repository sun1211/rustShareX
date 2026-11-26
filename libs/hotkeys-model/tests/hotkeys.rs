//! Ported from `$TS packages/core/test/hotkeys/hotkeys.test.ts` (11 cases) and the default-hotkey cases of
//! `apps/desktop/test/hotkeys.test.ts` (`[F-HK-07]` block, 2 cases; its Electron adapter cases are registration, R4-04).
// Test helpers panic on purpose: a panic is the failure report.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]
use sx_hotkeys_model::{
    HotkeyBinding, HotkeyEntry, HotkeyModifiers, HotkeyPlatform as P, INPUT_KEYS, binding_from_input_key,
    default_hotkeys, display_binding, find_conflict_for, find_conflicts, format_input_key, from_accelerator,
    global_hotkey_code, input_key_from_binding, input_key_from_code, is_valid_binding, key_code_of,
    key_name_of, parse_input_key, to_accelerator,
};

/// Builds a binding from letters: c = Ctrl, s = Shift, a = Alt, m = Meta.
fn bind(key: &str, mods: &str) -> HotkeyBinding {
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

const CTRL: u32 = 131_072;
const SHIFT: u32 = 65_536;
const ALT: u32 = 262_144;

/// Covers: [F-HK-10]
#[test]
fn decodes_numeric_keys() {
    // Original: HotkeyManager defaults, InputKey.Control | InputKey.PrintScreen
    assert_eq!(binding_from_input_key(CTRL | 44, false), bind("PrintScreen", "c"));
    assert_eq!(
        input_key_from_binding(&bind("PrintScreen", "cs")),
        CTRL | SHIFT | 44
    );
}

/// Covers: [F-HK-10]
#[test]
fn parses_and_formats_flag_names_in_dotnet_order() {
    assert_eq!(
        parse_input_key("PrintScreen, Control", false),
        bind("PrintScreen", "c")
    );
    assert_eq!(
        format_input_key(&bind("PrintScreen", "csa")),
        "PrintScreen, Shift, Control, Alt"
    );
    assert_eq!(format_input_key(&parse_input_key("None", false)), "None");
    assert_eq!(parse_input_key("Control, FutureKey", false).key, "");
}

/// Covers: [F-HK-10]
#[test]
fn round_trips_every_key_the_original_allows() {
    // Ported: for every (name, code) of INPUT_KEYS with Control added
    for (name, code) in INPUT_KEYS {
        let binding = binding_from_input_key(code | CTRL, false);
        // Aliases collapse to the first name with the same code
        assert_eq!(input_key_from_binding(&binding), code | CTRL, "{name}");
        assert_eq!(
            parse_input_key(&format_input_key(&binding), false),
            binding,
            "{name}"
        );
    }
}

/// Covers: [F-HK-10]
#[test]
fn carries_the_win_flag_separately() {
    assert!(parse_input_key("A", true).modifiers.meta);
    // The Win flag is not part of the numeric InputKey
    assert_eq!(input_key_from_binding(&bind("A", "m")), 65);
}

/// Covers: [F-HK-10]
#[test]
fn rejects_modifier_only_hotkeys() {
    assert!(!is_valid_binding(&bind("ControlKey", "")));
    assert!(!is_valid_binding(&bind("", "")));
    assert!(is_valid_binding(&bind("F5", "")));
}

/// Covers: [F-HK-10]
#[test]
fn accelerators_round_trip() {
    // Ported: it.each over (binding, accelerator) rows, one Rust test for the table
    let rows: &[(HotkeyBinding, &str)] = &[
        (bind("PrintScreen", "c"), "Control+PrintScreen"),
        (bind("D4", "cs"), "Control+Shift+4"),
        (bind("A", "am"), "Alt+Super+A"),
        (bind("F13", "s"), "Shift+F13"),
        (bind("NumPad7", ""), "num7"),
        (bind("Return", ""), "Enter"),
        (bind("Oemplus", "c"), "Control+="),
    ];
    // Each row converts both ways
    for (binding, accelerator) in rows {
        assert_eq!(to_accelerator(binding).as_deref(), Some(*accelerator));
        assert_eq!(from_accelerator(accelerator).as_ref(), Some(binding));
    }
}

/// Covers: [F-HK-10]
#[test]
fn refuses_unmappable_keys() {
    assert_eq!(to_accelerator(&bind("LButton", "")), None);
    assert_eq!(to_accelerator(&bind("ShiftKey", "")), None);
    assert_eq!(from_accelerator("Control+Nonsense"), None);
}

/// Covers: [F-HK-10] [FS-03-09]
#[test]
fn displays_per_os() {
    assert_eq!(
        display_binding(&bind("PrintScreen", "cs"), P::Windows),
        "Ctrl + Shift + PrtSc"
    );
    assert_eq!(display_binding(&bind("D4", "csm"), P::Macos), "⌃⇧⌘4");
    assert_eq!(display_binding(&bind("A", "m"), P::Linux), "Super + A");
    assert_eq!(display_binding(&bind("A", "m"), P::Windows), "Win + A");
}

/// Covers: [F-HK-10] [FS-03-09]
#[test]
fn uses_the_original_defaults_on_windows_and_linux() {
    // Original: HotkeyManager.GetDefaultHotkeyList
    let windows = default_hotkeys(P::Windows);
    let jobs: Vec<&str> = windows.iter().map(|d| d.job).collect();
    assert_eq!(
        jobs,
        [
            "RectangleRegion",
            "PrintScreen",
            "ActiveWindow",
            "ScreenRecorder",
            "ScreenRecorderGIF"
        ]
    );
    let keys: Vec<HotkeyBinding> = windows.iter().map(|d| d.binding.clone()).collect();
    assert_eq!(
        keys,
        [
            bind("PrintScreen", "c"),
            bind("PrintScreen", ""),
            bind("PrintScreen", "a"),
            bind("PrintScreen", "s"),
            bind("PrintScreen", "cs"),
        ]
    );
    assert_eq!(default_hotkeys(P::Linux), windows);
}

/// Covers: [F-HK-10] [FS-03-09]
#[test]
fn avoids_cmd_shift_3_4_5_on_macos_and_has_no_conflicts() {
    // X6: macOS defaults are Ctrl+Option+1..5
    let mac = default_hotkeys(P::Macos);
    assert_eq!(mac.len(), 5);
    // No default may use Cmd+Shift+3/4/5 (the system screenshot shortcuts)
    for d in &mac {
        let m = d.binding.modifiers;
        assert!(
            !(m.meta && m.shift && ["D3", "D4", "D5"].contains(&d.binding.key.as_str())),
            "{}",
            d.job
        );
        assert!(is_valid_binding(&d.binding), "{}", d.job);
        assert!(to_accelerator(&d.binding).is_some(), "{}", d.job);
        assert_eq!((m.ctrl, m.alt, m.shift, m.meta), (true, true, false, false));
    }
    let keys: Vec<&str> = mac.iter().map(|d| d.binding.key.as_str()).collect();
    assert_eq!(keys, ["D1", "D2", "D3", "D4", "D5"]);
    let entries: Vec<HotkeyEntry> = mac
        .iter()
        .enumerate()
        .map(|(i, d)| entry(&i.to_string(), d.job, d.binding.clone(), true))
        .collect();
    assert_eq!(find_conflicts(&entries), []);
}

fn entry(id: &str, job: &str, binding: HotkeyBinding, enabled: bool) -> HotkeyEntry {
    HotkeyEntry {
        id: id.to_owned(),
        job: job.to_owned(),
        binding,
        enabled,
    }
}

/// Covers: [F-HK-03]
#[test]
fn finds_duplicates_among_enabled_entries_only() {
    // Two enabled entries share F5, a disabled one and two unset ones do not count
    let f5 = bind("F5", "");
    let entries = vec![
        entry("a", "PrintScreen", f5.clone(), true),
        entry("b", "ActiveWindow", f5.clone(), true),
        entry("c", "CustomWindow", f5.clone(), false),
        entry("d", "ColorPicker", bind("", ""), true),
        entry("e", "Ruler", bind("", ""), true),
    ];
    // Exactly one group, in entry order
    let conflicts = find_conflicts(&entries);
    assert_eq!(conflicts.len(), 1);
    assert_eq!(conflicts[0].binding, f5);
    assert_eq!(conflicts[0].ids, ["a", "b"]);
    assert_eq!(
        find_conflict_for(&entries, "a", &f5).map(|e| e.id.as_str()),
        Some("b")
    );
    assert_eq!(find_conflict_for(&entries, "a", &bind("F6", "")), None);
    // A disabled entry never clashes with a candidate
    let only_disabled = vec![entry("c", "CustomWindow", bind("F7", ""), false)];
    assert!(find_conflict_for(&only_disabled, "a", &bind("F7", "")).is_none());
    assert_eq!(find_conflict_for(&entries, "a", &bind("", "")), None);
}

/// Covers: [F-HK-10] [FS-03-09]
#[test]
fn macos_defaults_never_claim_the_system_screenshot_accelerators() {
    // Ported: apps/desktop hotkeys.test.ts "macOS defaults never claim Cmd+Shift+3/4/5"
    let taken = [
        "Super+Shift+3",
        "Shift+Super+3",
        "Super+Shift+4",
        "Shift+Super+4",
        "Super+Shift+5",
        "Shift+Super+5",
    ];
    // No macOS default may use a system-reserved accelerator
    for d in default_hotkeys(P::Macos) {
        let accelerator = to_accelerator(&d.binding).unwrap_or_default();
        assert!(!taken.contains(&accelerator.as_str()), "{accelerator}");
    }
}

/// Covers: [F-HK-10] [FS-03-09]
#[test]
fn every_default_of_every_os_has_a_registrable_accelerator_and_none_repeats() {
    // Ported: apps/desktop hotkeys.test.ts "every default workflow of every OS has a registrable accelerator"
    for platform in [P::Windows, P::Macos, P::Linux] {
        let list: Vec<String> = default_hotkeys(platform)
            .iter()
            .filter_map(|d| to_accelerator(&d.binding))
            .collect();
        // Defaults with a binding are unique and expressible
        let mut unique = list.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), list.len(), "{platform:?}");
        assert!(!list.is_empty(), "{platform:?}");
        // Every default has an accelerator (none was dropped by filter_map)
        assert_eq!(list.len(), default_hotkeys(platform).len(), "{platform:?}");
    }
}

// Edge cases required by convention §17.2: empty, invalid, boundary and failure inputs.

/// Covers: [F-HK-10]
#[test]
fn key_lookup_is_case_insensitive_and_prefers_the_user_facing_alias() {
    // Boundary: the first alias wins on write except PrintScreen / PageUp / PageDown
    assert_eq!(key_code_of("printscreen"), Some(44));
    assert_eq!(key_code_of("SNAPSHOT"), Some(44));
    assert_eq!(key_name_of(44), Some("PrintScreen"));
    assert_eq!(key_name_of(33), Some("PageUp"));
    assert_eq!(key_name_of(34), Some("PageDown"));
    assert_eq!(key_name_of(13), Some("Return"));
    assert_eq!(key_name_of(20), Some("CapsLock"));
    // Failure path: names and codes the table does not have
    assert_eq!(key_code_of("Nope"), None);
    assert_eq!(key_code_of(""), None);
    assert_eq!(key_name_of(0), None);
    assert_eq!(key_name_of(7), None);
}

/// Covers: [F-HK-10]
#[test]
fn empty_and_malformed_input_key_text_gives_an_unset_binding() {
    assert_eq!(parse_input_key("", false), bind("", ""));
    assert_eq!(parse_input_key(" , ,", false), bind("", ""));
    // Only a modifier name: no key
    assert_eq!(parse_input_key("Shift", false), bind("", "s"));
    // The last key name wins
    assert_eq!(parse_input_key("A, B", false), bind("B", ""));
    // A numeric value whose low word is no known key keeps the modifiers only
    assert_eq!(binding_from_input_key(ALT | 7, false), bind("", "a"));
    assert_eq!(binding_from_input_key(0, false), bind("", ""));
    // An unset binding formats as None and encodes as 0
    assert_eq!(format_input_key(&bind("", "")), "None");
    assert_eq!(input_key_from_binding(&bind("", "")), 0);
}

/// Covers: [F-HK-10]
#[test]
fn accelerator_parsing_accepts_modifier_aliases_and_rejects_empty_keys() {
    assert_eq!(
        from_accelerator("CommandOrControl+shift+a"),
        Some(bind("A", "cs"))
    );
    assert_eq!(from_accelerator("Option+Cmd+F5"), Some(bind("F5", "am")));
    // No key at all, or a trailing separator, is not a binding
    assert_eq!(from_accelerator(""), None);
    assert_eq!(from_accelerator("Control+"), None);
    assert_eq!(from_accelerator("Control+Shift"), None);
    // Keys beyond the table: F25, an invalid binding
    assert_eq!(to_accelerator(&bind("F24", "")).as_deref(), Some("F24"));
    assert_eq!(to_accelerator(&bind("F25", "")), None);
    assert_eq!(to_accelerator(&bind("", "c")), None);
    // Aliases normalise to one accelerator
    assert_eq!(
        to_accelerator(&bind("Snapshot", "")).as_deref(),
        Some("PrintScreen")
    );
    assert_eq!(to_accelerator(&bind("return", "")).as_deref(), Some("Enter"));
    // An unset binding has no label
    assert_eq!(display_binding(&bind("", "c"), P::Windows), "");
    assert_eq!(
        display_binding(&bind("PrintScreen", "a"), P::Macos),
        "⌥PrintScreen"
    );
}

/// Covers: [F-HK-10]
#[test]
fn every_key_with_an_accelerator_survives_the_accelerator_round_trip() {
    // Property over the whole table: canonical names come back unchanged
    // Keys without an accelerator are skipped
    for (name, code) in INPUT_KEYS {
        let canonical = key_name_of(*code).unwrap_or_default();
        let binding = bind(name, "c");
        // Only keys that have an accelerator can round-trip
        if let Some(accelerator) = to_accelerator(&binding) {
            let back = from_accelerator(&accelerator);
            assert_eq!(back, Some(bind(canonical, "c")), "{name} → {accelerator}");
        }
    }
}

/// Covers: [F-HK-10]
#[test]
fn global_hotkey_codes_match_the_w3c_names_and_invert_the_recorder_mapping() {
    // Addition (card R2-15 Steps 1): InputKey → global-hotkey `Code` name
    let rows = [
        ("A", "KeyA"),
        ("Z", "KeyZ"),
        ("D1", "Digit1"),
        ("NumPad3", "Numpad3"),
        ("F5", "F5"),
        ("F24", "F24"),
        ("PrintScreen", "PrintScreen"),
        ("Snapshot", "PrintScreen"),
        ("Return", "Enter"),
        ("Left", "ArrowLeft"),
        ("Oemtilde", "Backquote"),
        ("Oem3", "Backquote"),
        ("OemQuestion", "Slash"),
        ("Scroll", "ScrollLock"),
        ("Back", "Backspace"),
    ];
    // Each row is checked on its own
    for (key, code) in rows {
        assert_eq!(global_hotkey_code(key).as_deref(), Some(code), "{key}");
    }
    // Failure path: modifiers-only and unknown keys have no code
    assert_eq!(global_hotkey_code("ControlKey"), None);
    assert_eq!(global_hotkey_code(""), None);
    assert_eq!(global_hotkey_code("Nope"), None);
    // Every InputKey that has a code maps back to its own canonical name through the recorder table
    for (name, code) in INPUT_KEYS {
        // Keys without a code are skipped
        if let Some(w3c) = global_hotkey_code(name) {
            let canonical = key_name_of(*code).unwrap_or_default();
            let back = input_key_from_code(&w3c).and_then(|k| key_code_of(&k));
            assert_eq!(back, Some(*code), "{name} → {w3c} (canonical {canonical})");
        }
    }
}
