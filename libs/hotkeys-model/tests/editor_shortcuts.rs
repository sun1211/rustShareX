//! The keys of the Studio editor (plan v8 U-36), against `$RL` `shortcuts.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use sx_hotkeys_model::{EDITOR_ACTIONS, EditorAction, EditorKey, EditorShortcuts, FixedAction, KeyOwner};

/// U-U36-1: the nine actions and their first keys. Covers: [F-RL-AP-06]
#[test]
fn nine_actions_have_their_default_keys() {
    let keys = EditorShortcuts::default();
    // Written the way a user says it
    let text = |action| {
        let EditorKey {
            key,
            ctrl,
            shift,
            alt,
        } = keys.key(action);
        // Only the keys that are held
        let mark = |on: bool, name: &str| if on { format!("{name}+") } else { String::new() };
        mark(ctrl, "ctrl") + &mark(shift, "shift") + &mark(alt, "alt") + &key
    };
    assert_eq!(
        EDITOR_ACTIONS.map(text),
        [
            "z",
            "ctrl+b",
            "q",
            "w",
            "a",
            "f",
            "ctrl+d",
            "ctrl+shift+d",
            "space"
        ]
    );
}

/// U-U36-2, U-U36-3: a key that something else has is refused with its owner; the key an action has already is free for it.
/// Covers: [F-RL-AP-06]
#[test]
fn a_key_belongs_to_one_action_only() {
    let mut keys = EditorShortcuts::default();
    let split = EditorAction::SplitClip;
    let tab = keys.set(split, EditorKey::plain("Tab"));
    assert_eq!(tab, Err(KeyOwner::Fixed(FixedAction::NextAnnotation)));
    let zoom = keys.set(split, EditorKey::plain("z"));
    assert_eq!(zoom, Err(KeyOwner::Configurable(EditorAction::AddZoom)));
    assert_eq!(keys, EditorShortcuts::default());
    assert_eq!(keys.set(split, EditorKey::ctrl("b")), Ok(()));
    // A new key works, the old one does nothing
    keys.set(split, EditorKey::ctrl("s")).unwrap();
    assert_eq!(
        keys.owner(&EditorKey::ctrl("S")),
        Some(KeyOwner::Configurable(split))
    );
    assert_eq!(keys.owner(&EditorKey::ctrl("b")), None);
}

/// The file brings the keys back; swapped keys stay swapped, a stolen or damaged key falls back to its default.
/// Covers: [F-RL-AP-06]
#[test]
fn the_file_keeps_the_keys_and_never_a_conflict() {
    // Two actions with new keys, one of them free only since the other moved
    let mut keys = EditorShortcuts::default();
    keys.set(EditorAction::AddKeyframe, EditorKey::plain("k"))
        .unwrap();
    keys.set(EditorAction::TrimStart, EditorKey::plain("f")).unwrap();
    let text = keys.to_json();
    assert!(text.contains("\"version\": 1"));
    let read = EditorShortcuts::from_json(&text);
    assert!(
        EDITOR_ACTIONS
            .iter()
            .all(|action| read.key(*action) == keys.key(*action))
    );
    let odd = r#"{"version":1,"addZoom":{"key":"tab"},"splitClip":{"key":7},"trimEnd":{"key":"x"}}"#;
    let read = EditorShortcuts::from_json(odd);
    assert_eq!(read.key(EditorAction::AddZoom), EditorKey::plain("z"));
    assert_eq!(read.key(EditorAction::SplitClip), EditorKey::ctrl("b"));
    assert_eq!(read.key(EditorAction::TrimEnd), EditorKey::plain("x"));
    // A later version or no file at all
    for text in [r#"{"version":2,"addZoom":{"key":"x"}}"#, "", "no"] {
        assert_eq!(EditorShortcuts::from_json(text), EditorShortcuts::default());
    }
}
