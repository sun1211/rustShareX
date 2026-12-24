//! What the keys do with the selected blocks (plan v8 U-33 and U-35): pure rules here, the commands in `edit.rs`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use sx_feature_studio::edit::{Recording, apply, select_one};
use sx_feature_studio::selection::{accepts_keys, delete_ops, next_annotation};
use sx_feature_studio::timeline_model::{BlockKind, blocks};
use sx_studio_model::{AnnotationKind, Clip, Editor, PlaceError, Selection};

/// U-U35-1, U-U35-2: a text field or a character that is being put together keeps the keys. Covers: [F-RL-TL-12]
#[test]
fn keys_belong_to_a_text_while_it_is_written() {
    assert!(accepts_keys(false, false));
    assert!(!accepts_keys(true, false));
    assert!(!accepts_keys(false, true));
}

/// Two clips and one block of every other kind.
fn editor() -> Editor {
    let clip = |id: &str, start_ms: i64| Clip {
        id: id.into(),
        start_ms,
        end_ms: start_ms + 5000,
        source_start_ms: Some(start_ms),
        ..Clip::default()
    };
    let mut editor = Editor {
        clips: vec![clip("a", 0), clip("b", 5000)],
        ..Editor::default()
    };
    // One block of each kind over the first clip
    editor.add_zoom(1000, 10_000).unwrap();
    editor.add_speed(1000, 10_000).unwrap();
    editor
        .add_annotation(AnnotationKind::Text, "one", 1000, 10_000)
        .unwrap();
    editor.add_caption(1000, 2000, "two");
    editor.add_audio("/m/a.mp3", 1000, 1000, 10_000).unwrap();
    editor
}

/// E-U35-3 as a rule: every kind of block is removed when it is selected, and nothing else is. Covers: [F-RL-TL-12]
#[test]
fn a_block_of_every_kind_can_be_removed() {
    let before = editor();
    let recording = Recording {
        duration_ms: 10_000,
        samples: &[],
    };
    // Every kind
    for kind in [
        BlockKind::Clip,
        BlockKind::Zoom,
        BlockKind::Speed,
        BlockKind::Annotation,
        BlockKind::Caption,
        BlockKind::Audio,
    ] {
        let id = blocks(&before)
            .into_iter()
            .find(|one| one.kind == kind)
            .unwrap()
            .id;
        let mut after = before.clone();
        // One operation here, several with more clips selected
        for op in delete_ops(&select_one(kind, id.clone())) {
            apply(&mut after, op, &recording).unwrap();
        }
        let left = blocks(&after);
        assert!(
            !left.iter().any(|one| one.kind == kind && one.id == id),
            "{kind:?}"
        );
        // Blocks over a removed clip follow it or go with it; without a clip only the selected block goes
        if kind != BlockKind::Clip {
            assert_eq!(left.len(), blocks(&before).len() - 1, "{kind:?}");
        }
    }
    assert!(delete_ops(&Selection::default()).is_empty());
}

/// U-U35-4 as a rule: a copy goes where it was asked for, or behind the blocks in the way, with its whole length.
/// Covers: [F-RL-TL-13]
#[test]
fn a_copy_goes_to_the_first_place_with_room() {
    let mut editor = editor();
    let id = editor.zooms[0].id.clone();
    editor.zooms[0].end_ms = 3000;
    let copied = editor.copy_of(&select_one(BlockKind::Zoom, id)).unwrap();
    // Over the zoom itself, so it goes behind it
    let selection = editor.insert_copy(&copied, 1500, 10_000).unwrap();
    let copy = |editor: &Editor, id: &Option<String>| {
        let zoom = editor.zooms.iter().find(|zoom| Some(&zoom.id) == id.as_ref());
        zoom.map(|zoom| (zoom.start_ms, zoom.end_ms)).unwrap()
    };
    assert_eq!(copy(&editor, &selection.zoom), (3000, 5000));
    let free = editor.insert_copy(&copied, 7000, 10_000).unwrap();
    assert_eq!(copy(&editor, &free.zoom), (7000, 9000));
    // Not enough is left before the end
    assert_eq!(
        editor.insert_copy(&copied, 8500, 10_000),
        Err(PlaceError::NoSpace)
    );
    assert_eq!(editor.zooms.len(), 3);
    // Clips, captions and speed regions belong to their footage
    let clip = select_one(BlockKind::Clip, "a".into());
    assert_eq!(editor.copy_of(&clip), None);
}

/// E-U35-5 as a rule: three annotations at one moment, stepped through from back to front and backwards. Covers: [F-RL-TL-13]
#[test]
fn tab_steps_through_the_annotations_shown_now() {
    // One long clip
    let mut editor = Editor {
        clips: vec![Clip {
            id: "a".into(),
            end_ms: 10_000,
            ..Clip::default()
        }],
        ..Editor::default()
    };
    let mut add = |at| {
        editor
            .add_annotation(AnnotationKind::Text, "", at, 10_000)
            .unwrap()
    };
    let ids = [add(1000), add(1000), add(1000)];
    // This one is shown later
    add(9000);
    let mut seen = Vec::new();
    let mut selected: Option<String> = None;
    // Once around
    for _ in 0..4 {
        selected = next_annotation(&editor, selected.as_deref(), 1100, false);
        seen.push(selected.clone().unwrap());
    }
    assert_eq!(seen, [&ids[0], &ids[1], &ids[2], &ids[0]].map(Clone::clone));
    let back = next_annotation(&editor, Some(&ids[0]), 1100, true);
    assert_eq!(back.as_ref(), Some(&ids[2]));
    assert_eq!(next_annotation(&editor, None, 5000, false), None);
}
