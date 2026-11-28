//! The annotation clipboard and the context menu entries. Ported from `$TS packages/ui-dom/test/editor-interactions.test.tsx`.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::indexing_slicing
)]

use sx_annotations::{Kind, pt};
use sx_editor_core::{EditorCore, EditorTool, ImageEditorOptions, PointerInput};
use sx_feature_editor::annotation_clipboard::AnnotationClipboard;
use sx_feature_editor::context_menu::{ContextMenuState, MenuEntry, context_menu_entries};
use sx_raster::RgbaImage;

/// A white 400x300 picture in a core.
fn core_with_picture() -> EditorCore {
    let mut core = EditorCore::new(ImageEditorOptions::default());
    core.load_image(RgbaImage::new(400, 300, vec![255; 400 * 300 * 4]).unwrap());
    core
}

/// Draws one annotation of `tool` from (20, 20) to (100, 90).
fn draw(core: &mut EditorCore, tool: EditorTool) {
    // A drag across the picture draws one rectangle
    core.set_active_tool(tool);
    core.pointer_down(&PointerInput::at(pt(20.0, 20.0)));
    core.pointer_move(&PointerInput::at(pt(60.0, 40.0)));
    core.pointer_move(&PointerInput::at(pt(100.0, 90.0)));
    core.pointer_up(&PointerInput::at(pt(100.0, 90.0)));
}

/// Covers: [F-ED-25][S-ED-01] copy keeps a snapshot, paste adds an offset copy with a new id and selects it, cut removes the original
#[test]
fn copy_paste_and_cut_work_on_the_selected_annotation() {
    let mut core = core_with_picture();
    draw(&mut core, EditorTool::Rectangle);
    core.set_active_tool(EditorTool::Select);
    let first_id = core.annotations()[0].id.clone();
    core.select(Some(&first_id));
    let mut clipboard = AnnotationClipboard::default();
    // 1. Nothing copied yet.
    assert!(!clipboard.has_content());
    assert!(clipboard.paste(&mut core, "x").is_none());
    // 2. Copy, then two pastes: each moves a further 10 px and the last is selected.
    assert!(clipboard.copy(&core));
    let first = clipboard.paste(&mut core, "copy-1").unwrap();
    let second = clipboard.paste(&mut core, "copy-2").unwrap();
    let ids: Vec<&str> = core.annotations().iter().skip(1).map(|a| a.id.as_str()).collect();
    assert_eq!(ids, ["copy-1", "copy-2"]);
    assert_eq!(
        (first.start_point, second.start_point),
        (pt(30.0, 30.0), pt(40.0, 40.0))
    );
    assert_eq!(core.selected_annotation().map(|a| a.id.as_str()), Some("copy-2"));
    // 3. Cut removes the selected annotation.
    core.select(Some("copy-2"));
    assert!(clipboard.cut(&mut core));
    assert!(core.annotations().iter().all(|a| a.id != "copy-2"));
    // 4. Without a selection neither works.
    core.select(None);
    assert!(!clipboard.copy(&core));
    assert!(!clipboard.cut(&mut core));
}

/// Covers: [F-ED-25][S-ED-01] pasting a freehand stroke moves its whole path
#[test]
fn pasting_a_freehand_stroke_moves_its_whole_path() {
    // A stroke with several points, pasted once
    let mut core = core_with_picture();
    draw(&mut core, EditorTool::Freehand);
    core.set_active_tool(EditorTool::Select);
    let id = core.annotations()[0].id.clone();
    core.select(Some(&id));
    let mut clipboard = AnnotationClipboard::default();
    clipboard.copy(&core);
    let pasted = clipboard.paste(&mut core, "p").unwrap();
    // The pasted annotation is the last one
    let (Kind::Freehand { points: moved, .. }, Kind::Freehand { points: original, .. }) =
        (&pasted.kind, &core.annotations()[0].kind)
    else {
        panic!("a freehand stroke was drawn");
    };
    assert_eq!(moved[0], pt(original[0].x + 10.0, original[0].y + 10.0));
}

/// The ids of the disabled items.
fn disabled(entries: &[MenuEntry]) -> Vec<&'static str> {
    entries
        .iter()
        .filter_map(|e| match e {
            MenuEntry::Item {
                id, disabled: true, ..
            } => Some(*id),
            MenuEntry::Item { .. } | MenuEntry::Separator { .. } => None,
        })
        .collect()
}

/// The state with everything applicable.
const ALL_ON: ContextMenuState = ContextMenuState {
    can_undo: true,
    can_redo: true,
    has_selection: true,
    has_annotations: true,
    can_paste: true,
    toolbars_hidden: false,
};

/// Covers: [F-ED-25][S-ED-01] entries are disabled when they do not apply and switch the toolbar label
#[test]
fn entries_are_disabled_when_they_do_not_apply() {
    // 1. Nothing applies: the thirteen actions are disabled, the toolbar toggle never is.
    let off = ContextMenuState {
        can_undo: false,
        can_redo: false,
        has_selection: false,
        has_annotations: false,
        can_paste: false,
        toolbars_hidden: false,
    };
    assert_eq!(
        disabled(&context_menu_entries(off, false)),
        [
            "undo",
            "redo",
            "delete",
            "deleteAll",
            "flatten",
            "cut",
            "copy",
            "paste",
            "duplicate",
            "bringToFront",
            "bringForward",
            "sendBackward",
            "sendToBack"
        ]
    );
    // 2. Everything applies, toolbars hidden: nothing disabled and the last label offers to show them.
    let on = context_menu_entries(
        ContextMenuState {
            toolbars_hidden: true,
            ..ALL_ON
        },
        false,
    );
    assert!(disabled(&on).is_empty());
    // Only command rows can be disabled
    let Some(MenuEntry::Item { label, .. }) = on.last() else {
        panic!("the last entry is an item")
    };
    assert_eq!(*label, "editor-menu-showToolbars");
}

/// Items only, as `(id, shortcut)`.
fn shortcuts(entries: &[MenuEntry]) -> Vec<(&'static str, String)> {
    entries
        .iter()
        .filter_map(|e| match e {
            MenuEntry::Item { id, shortcut, .. } => Some((*id, shortcut.clone())),
            MenuEntry::Separator { .. } => None,
        })
        .collect()
}

/// Covers: [F-ED-25] every entry carries the original's icon and shortcut hint
#[test]
fn every_entry_carries_the_originals_icon_and_shortcut() {
    let entries = context_menu_entries(ALL_ON, false);
    let expected = [
        ("undo", "Ctrl+Z"),
        ("redo", "Ctrl+Y"),
        ("delete", "Delete"),
        ("deleteAll", "Shift+Delete"),
        ("flatten", "Ctrl+Shift+F"),
        ("cut", "Ctrl+X"),
        ("copy", "Ctrl+C"),
        ("paste", "Ctrl+V"),
        ("duplicate", "Ctrl+D"),
        ("bringToFront", "Home"),
        ("bringForward", "PageUp"),
        ("sendBackward", "PageDown"),
        ("sendToBack", "End"),
        ("toggleToolbars", "Ctrl+H"),
    ]
    .map(|(id, key)| (id, key.to_owned()));
    assert_eq!(shortcuts(&entries), expected);
    // Every row has an icon.
    assert!(entries.iter().all(|e| match e {
        MenuEntry::Item { icon, .. } => !icon.is_empty(),
        MenuEntry::Separator { .. } => true,
    }));
}

/// Covers: [F-ED-25] macOS hints use the system symbols
#[test]
fn macos_hints_use_the_system_symbols() {
    let hints = shortcuts(&context_menu_entries(ALL_ON, true));
    let hint = |id: &str| {
        hints
            .iter()
            .find(|(i, _)| *i == id)
            .map(|(_, s)| s.as_str())
            .unwrap()
    };
    assert_eq!(
        [
            "undo",
            "redo",
            "delete",
            "deleteAll",
            "flatten",
            "copy",
            "bringToFront",
            "bringForward",
            "toggleToolbars"
        ]
        .map(hint),
        ["⌘Z", "⇧⌘Z", "⌫", "⇧⌫", "⇧⌘F", "⌘C", "↖", "⇞", "⌃H"]
    );
}
