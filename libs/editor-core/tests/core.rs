//! Ported from `$TS packages/core/test/editor/editor-core.test.ts` (the `EditorCore` cases).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp,
    clippy::wildcard_enum_match_arm,
    missing_docs,
    clippy::missing_docs_in_private_items
)]

use sx_annotations::{AnnotationType, Kind, Pt, TextExtent, TextMeasurer, create_annotation, pt};
use sx_editor_core::{
    EditorCore, EditorEvent, EditorTool, HandleKind, ImageEditorOptions, KeyModifiers, MAX_CANVAS_MEMENTOS,
    MAX_MEMENTOS, PointerButton, PointerInput, RectXywh, StylePatch, ToolbarItemOptions,
    create_toolbar_from_options,
};
use sx_raster::RgbaImage;

/// A solid picture.
fn solid(width: u32, height: u32, r: u8, g: u8, b: u8) -> RgbaImage {
    let data = (0..width * height).flat_map(|_| [r, g, b, 255]).collect();
    RgbaImage::new(width, height, data).unwrap()
}

/// The pixel at (x, y).
fn px(image: &RgbaImage, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * image.width() + x) * 4) as usize;
    image.data()[i..i + 4].try_into().unwrap()
}

/// Ten pixels per character, like the `$TS` test measurer.
struct Ruler;

impl TextMeasurer for Ruler {
    fn measure(&self, text: &str, _size: f64, _bold: bool) -> TextExtent {
        TextExtent {
            width: text.chars().count() as f64 * 10.0,
            ascent: 8.0,
            descent: 2.0,
        }
    }
}

/// Modifiers of a key press: only the named ones are held.
fn mods(ctrl: bool, shift: bool, alt: bool) -> KeyModifiers {
    KeyModifiers {
        ctrl,
        shift,
        alt,
        meta: false,
    }
}

/// A tiny hotkey matcher for the tests: `Ctrl+B` style text against the key and modifiers (the real parser is in `hotkeys-model`).
fn matcher(text: &str, key: &str, m: KeyModifiers) -> bool {
    let mut want = KeyModifiers::default();
    let mut main = "";
    // Every part but the last is a modifier
    for part in text.split('+') {
        // Known modifier names set a flag, anything else is the main key
        match part {
            "Ctrl" => want.ctrl = true,
            "Shift" => want.shift = true,
            "Alt" => want.alt = true,
            other => main = other,
        }
    }
    main.eq_ignore_ascii_case(key) && want == m
}

/// An editor with a 200 x 100 white picture and deterministic ids `a1`, `a2`, …
fn editor(tool: EditorTool) -> EditorCore {
    let mut core = EditorCore::new(ImageEditorOptions::default());
    let mut counter = 0;
    // Predictable ids keep the assertions readable
    core.set_id_generator(Box::new(move || {
        counter += 1;
        format!("a{counter}")
    }));
    core.set_env(Some(Box::new(Ruler)));
    core.set_hotkey_matcher(Box::new(matcher));
    // The picture gives the canvas its size
    core.load_image(solid(200, 100, 255, 255, 255));
    core.set_active_tool(tool);
    core
}

/// A pointer input with options.
fn input(p: Pt, shift: bool, ctrl: bool) -> PointerInput {
    PointerInput {
        shift,
        ctrl,
        ..PointerInput::at(p)
    }
}

/// A drag from `from` to `to` with the active tool.
fn drag(core: &mut EditorCore, from: Pt, to: Pt) {
    drag_with(core, from, to, false, false);
}

/// A drag with Shift and Ctrl state.
fn drag_with(core: &mut EditorCore, from: Pt, to: Pt, shift: bool, ctrl: bool) {
    core.pointer_down(&input(from, shift, ctrl));
    core.pointer_move(&input(to, shift, ctrl));
    core.pointer_up(&input(to, shift, ctrl));
}

/// A click.
fn click(core: &mut EditorCore, p: Pt) {
    core.pointer_down(&PointerInput::at(p));
    core.pointer_up(&PointerInput::at(p));
}

/// The ids of the annotations.
fn ids(core: &EditorCore) -> Vec<String> {
    core.annotations().iter().map(|a| a.id.clone()).collect()
}

/// Covers: [F-ED-25]
/// Ports: R3-16 editor-core#1
#[test]
fn rectangle_is_created_by_dragging_selected_and_undo_redo() {
    let mut core = editor(EditorTool::Rectangle);
    drag(&mut core, pt(10.0, 10.0), pt(60.0, 40.0));
    let a = &core.annotations()[0];
    assert_eq!(
        (a.annotation_type(), a.start_point, a.end_point),
        (AnnotationType::Rectangle, pt(10.0, 10.0), pt(60.0, 40.0))
    );
    assert_eq!(core.selected_annotation().unwrap().id, "a1");
    // The style of the tool is applied
    assert_eq!((a.stroke_width, a.stroke_color.as_str()), (4.0, "#FFF23C3C"));
    core.undo();
    assert!(core.annotations().is_empty());
    assert!(core.can_redo());
    core.redo();
    assert_eq!(core.annotations().len(), 1);
    assert_eq!(core.selected_annotation().unwrap().id, "a1");
}

/// Covers: [F-ED-25]
/// Ports: R3-16 editor-core#2
#[test]
fn tiny_drag_creates_nothing_shift_squares_ctrl_moves() {
    let mut core = editor(EditorTool::Ellipse);
    drag(&mut core, pt(10.0, 10.0), pt(12.0, 13.0));
    assert!(core.annotations().is_empty());
    // Square: the larger side wins and it grows away from the start
    drag_with(&mut core, pt(100.0, 80.0), pt(60.0, 70.0), true, false);
    assert_eq!(
        (core.annotations()[0].start_point, core.annotations()[0].end_point),
        (pt(60.0, 40.0), pt(100.0, 80.0))
    );
    // Ctrl moves the shape being drawn
    core.pointer_down(&input(pt(10.0, 10.0), false, false));
    core.pointer_move(&input(pt(50.0, 50.0), false, false));
    core.pointer_move(&input(pt(60.0, 60.0), false, true));
    core.pointer_up(&input(pt(60.0, 60.0), false, true));
    assert_eq!(
        (core.annotations()[1].start_point, core.annotations()[1].end_point),
        (pt(20.0, 20.0), pt(60.0, 60.0))
    );
}

/// Covers: [F-ED-25]
/// Ports: R3-16 editor-core#3
#[test]
fn lines_snap_with_shift_and_freehand_is_not_selected() {
    let mut core = editor(EditorTool::Line);
    drag_with(&mut core, pt(10.0, 10.0), pt(60.0, 20.0), true, false);
    let end = core.annotations()[0].end_point;
    // Shift snaps to the horizontal and keeps the dragged length
    assert!((end.y - 10.0).abs() < 1e-9);
    assert!((end.x - (10.0 + 50.0_f64.hypot(10.0))).abs() < 1e-9);
    core.set_active_tool(EditorTool::Freehand);
    // Ctrl-press so the existing line is not picked up
    core.pointer_down(&input(pt(5.0, 5.0), false, true));
    core.pointer_move(&PointerInput::at(pt(15.0, 25.0)));
    core.pointer_move(&PointerInput::at(pt(30.0, 10.0)));
    core.pointer_up(&PointerInput::at(pt(30.0, 10.0)));
    // The stroke must hold every visited point
    let Kind::Freehand { points, .. } = &core.annotations()[1].kind else {
        panic!("freehand expected")
    };
    assert_eq!(points, &[pt(5.0, 5.0), pt(15.0, 25.0), pt(30.0, 10.0)]);
    // Starting to draw cleared the line's selection and the freehand is not selected afterwards
    assert!(core.selected_annotation().is_none());
}

/// The step numbers of the list.
fn numbers(core: &EditorCore) -> Vec<i32> {
    core.annotations()
        .iter()
        .filter_map(|a| {
            // Only step annotations carry a number
            if let Kind::Number { number, .. } = &a.kind {
                Some(*number)
            } else {
                None
            }
        })
        .collect()
}

/// Covers: [F-ED-25]
/// Ports: R3-16 editor-core#4
#[test]
fn steps_count_up_and_renumber_on_delete_and_undo_recalculates() {
    let mut core = editor(EditorTool::Step);
    // Three clicks place three steps
    for x in [20.0, 60.0, 100.0] {
        click(&mut core, pt(x, 50.0));
    }
    assert_eq!(numbers(&core), [1, 2, 3]);
    assert_eq!(core.number_counter(), 4);
    // Removing the first step renumbers the rest
    core.remove_annotation("a1");
    assert_eq!(numbers(&core), [1, 2]);
    assert_eq!(core.number_counter(), 3);
    // Undo restores the removed step and the counter
    core.undo();
    assert_eq!(numbers(&core), [1, 2, 3]);
    assert_eq!(core.number_counter(), 4);
}

/// Covers: [F-ED-25]
/// Ports: R3-16 editor-core#5
#[test]
fn balloon_asks_for_text_and_blank_text_creates_nothing() {
    let mut core = editor(EditorTool::SpeechBalloon);
    core.take_events();
    drag(&mut core, pt(10.0, 10.0), pt(100.0, 50.0));
    let edits: Vec<_> = core
        .take_events()
        .into_iter()
        .filter(|e| matches!(e, EditorEvent::EditAnnotation(_)))
        .collect();
    assert_eq!(edits.len(), 1);
    core.set_active_tool(EditorTool::Text);
    core.take_events();
    click(&mut core, pt(20.0, 70.0));
    let draft = core
        .take_events()
        .into_iter()
        .find_map(|e| {
            // Pick the draft out of the emitted events
            if let EditorEvent::TextCreationRequested { draft, .. } = e {
                Some(draft)
            } else {
                None
            }
        })
        .unwrap();
    assert!(core.commit_text_creation(&draft, "   ", (50.0, 20.0)).is_none());
    assert_eq!(core.annotations().len(), 1);
    let created = core.commit_text_creation(&draft, "Hello", (50.0, 20.0)).unwrap();
    // The glyphs start at the click; the box adds the inset (padding + outline) on every side
    let inset = 8.0 + created.stroke_width;
    assert_eq!(
        (created.start_point, created.end_point),
        (pt(20.0 - inset, 70.0 - inset), pt(70.0 + inset, 90.0 + inset))
    );
    assert_eq!(core.annotations().len(), 2);
    assert_eq!(core.selected_annotation().unwrap().id, created.id);
    // Editing refits the box around the same glyph origin
    core.commit_text_edit(&created.id, "Hello world", (120.0, 40.0));
    let edited = &core.annotations()[1];
    assert_eq!(edited.end_point, pt(140.0 + inset, 110.0 + inset));
}

/// Covers: [F-ED-08]
/// Ports: R3-16 editor-core#7
#[test]
fn trailing_blank_lines_are_dropped_on_commit() {
    let mut core = editor(EditorTool::Text);
    // A click asks the host for text
    click(&mut core, pt(20.0, 70.0));
    let draft = core
        .take_events()
        .into_iter()
        .find_map(|e| {
            // Pick the draft out of the emitted events
            if let EditorEvent::TextCreationRequested { draft, .. } = e {
                Some(draft)
            } else {
                None
            }
        })
        .unwrap();
    let created = core
        .commit_text_creation(&draft, "Hello\n", (50.0, 20.0))
        .unwrap();
    // Reads the text of the first annotation
    let text = |c: &EditorCore| match &c.annotations()[0].kind {
        Kind::Text { text, .. } => text.clone(),
        _ => panic!("text expected"),
    };
    assert_eq!(text(&core), "Hello");
    core.commit_text_edit(&created.id, "a\n\nb \r\n  \n", (50.0, 60.0));
    assert_eq!(text(&core), "a\n\nb ");
}

/// A measurer of one font size per character that wraps at `max_width`.
fn wrapping_measurer() -> sx_editor_core::TextBoxMeasurer {
    Box::new(|text, font, max_width| {
        let chars = text.chars().count().max(1) as f64;
        let per_line = max_width.map_or(chars, |w| (w / font.size).floor().max(1.0));
        (
            chars.min(per_line) * font.size,
            (chars / per_line).ceil() * font.size,
        )
    })
}

/// Covers: [F-ED-09]
/// Ports: R3-16 editor-core#9
#[test]
fn balloon_grows_taller_when_text_needs_more_lines() {
    let mut core = editor(EditorTool::SpeechBalloon);
    drag(&mut core, pt(20.0, 20.0), pt(220.0, 120.0));
    // The balloon's font size scales the measured text
    let font = match &core.annotations()[0].kind {
        Kind::SpeechBalloon { font_size, .. } => *font_size,
        _ => panic!("balloon expected"),
    };
    core.set_text_measurer(Some(wrapping_measurer()));
    let height = |c: &EditorCore| c.annotations()[0].end_point.y - c.annotations()[0].start_point.y;
    core.commit_text_edit("a1", "ab", (2.0 * font, font));
    // Short text fits: the body keeps the size the user drew
    assert_eq!(height(&core), 100.0);
    core.commit_text_edit("a1", &"a".repeat(40), (0.0, 0.0));
    // 176 px inner width holds fewer than 40 characters per line, so the body grew to hold every line plus its padding
    let lines = (40.0 / (176.0 / font).floor()).ceil();
    assert_eq!(height(&core), lines * font + 24.0);
}

/// Covers: [F-ED-09]
/// Ports: R3-16 editor-core#11
#[test]
fn narrowing_a_text_box_wraps_and_grows_taller() {
    let mut core = editor(EditorTool::Text);
    click(&mut core, pt(20.0, 70.0));
    let draft = core
        .take_events()
        .into_iter()
        .find_map(|e| {
            // Pick the draft out of the emitted events
            if let EditorEvent::TextCreationRequested { draft, .. } = e {
                Some(draft)
            } else {
                None
            }
        })
        .unwrap();
    // The draft's font size drives the measured width
    let Kind::Text { font_size: font, .. } = draft.kind else {
        panic!("text expected")
    };
    core.set_text_measurer(Some(wrapping_measurer()));
    let created = core
        .commit_text_creation(&draft, "abcdefgh", (8.0 * font, font))
        .unwrap();
    // Selecting shows the resize handles
    core.select(Some(&created.id));
    let inset = 8.0 + created.stroke_width;
    // Drag the right-centre handle left by four characters
    let handle = core
        .selection_handles()
        .into_iter()
        .find(|h| h.kind == HandleKind::RightCenter)
        .unwrap();
    let to = pt(handle.position.x - 4.0 * font, handle.position.y);
    core.pointer_down(&PointerInput::at(handle.position));
    core.pointer_move(&PointerInput::at(to));
    core.pointer_up(&PointerInput::at(to));
    let n = &core.annotations()[0];
    // Half the width holds four characters per line → two lines; the top stays where it was
    assert_eq!(
        (
            n.end_point.x - n.start_point.x,
            n.end_point.y - n.start_point.y,
            n.start_point.y
        ),
        (
            8.0 * font + inset * 2.0 - 4.0 * font,
            2.0 * font + inset * 2.0,
            created.start_point.y
        )
    );
}

/// Covers: [F-ED-08]
/// Ports: R3-16 editor-core#8
#[test]
fn style_change_refits_selected_text_box() {
    let mut core = editor(EditorTool::Text);
    click(&mut core, pt(20.0, 70.0));
    let draft = core
        .take_events()
        .into_iter()
        .find_map(|e| {
            // Pick the draft out of the emitted events
            if let EditorEvent::TextCreationRequested { draft, .. } = e {
                Some(draft)
            } else {
                None
            }
        })
        .unwrap();
    let created = core.commit_text_creation(&draft, "Hi", (100.0, 20.0)).unwrap();
    // One font-size square per character
    core.set_text_measurer(Some(Box::new(|text, font, _| {
        (text.chars().count() as f64 * font.size, font.size)
    })));
    // A bigger font and thicker stroke must refit the box
    core.change_style(&StylePatch {
        font_size: Some(60.0),
        stroke_width: Some(4.0),
        ..StylePatch::default()
    });
    let refitted = &core.annotations()[0];
    let inset = 8.0 + 4.0;
    // Same glyph origin; the box is the measured size plus the new inset
    assert_eq!(refitted.end_point, pt(20.0 + 120.0 + inset, 70.0 + 60.0 + inset));
    assert_eq!(refitted.start_point, pt(20.0 - inset, 70.0 - inset));
    assert_ne!(created.end_point, refitted.end_point);
}

/// Covers: [F-ED-09]
/// Ports: R3-16 editor-core#12
#[test]
fn balloon_click_places_font_sized_box_and_asks_for_text() {
    let mut core = editor(EditorTool::SpeechBalloon);
    core.take_events();
    // A drag draws the first balloon, a plain click the second
    drag(&mut core, pt(10.0, 10.0), pt(100.0, 50.0));
    click(&mut core, pt(200.0, 150.0));
    assert_eq!(core.annotations().len(), 2);
    let second = &core.annotations()[1];
    assert_eq!(core.annotations()[0].start_point, pt(10.0, 10.0));
    assert_eq!(second.start_point, pt(200.0, 150.0));
    // The click box is sized from the balloon's font
    let Kind::SpeechBalloon { font_size, .. } = second.kind else {
        panic!("balloon expected")
    };
    assert_eq!(
        second.end_point,
        pt(200.0 + font_size * 8.0, 150.0 + font_size * 3.0)
    );
    // Both balloons asked the host for text
    let edits: Vec<String> = core
        .take_events()
        .into_iter()
        .filter_map(|e| {
            // Keep only the edit requests
            if let EditorEvent::EditAnnotation(a) = e {
                Some(a.id)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(edits, ["a1", "a2"]);
}

/// Covers: [F-ED-09]
/// Ports: R3-16 editor-core#10
#[test]
fn freehand_arrow_option_applies_to_new_strokes_only() {
    let mut core = editor(EditorTool::Freehand);
    drag(&mut core, pt(5.0, 5.0), pt(30.0, 10.0));
    // Turn the arrow head on after the first stroke exists
    core.change_style(&StylePatch {
        freehand_arrow: Some(true),
        ..StylePatch::default()
    });
    drag(&mut core, pt(5.0, 40.0), pt(30.0, 45.0));
    // Only the second stroke has a head
    let heads: Vec<bool> = core
        .annotations()
        .iter()
        .map(|a| matches!(a.kind, Kind::Freehand { arrow_head: true, .. }))
        .collect();
    assert_eq!(heads, [false, true]);
}

/// Covers: [F-ED-19][F-ED-24]
/// Ports: R3-16 editor-core#13
#[test]
fn smart_eraser_takes_color_under_start_and_spotlight_keeps_canvas_size() {
    let mut core = editor(EditorTool::SmartEraser);
    // A uniform picture so the sampled colour is known
    core.load_image(solid(200, 100, 10, 20, 30));
    drag(&mut core, pt(20.0, 20.0), pt(80.0, 60.0));
    let a = &core.annotations()[0];
    assert_eq!((a.fill_color.as_str(), a.stroke_width), ("#0A141E", 0.0));
    core.set_active_tool(EditorTool::Spotlight);
    drag(&mut core, pt(100.0, 10.0), pt(150.0, 60.0));
    // The spotlight records the canvas size it was drawn on
    let Kind::Spotlight {
        canvas_size,
        darken_opacity,
        ..
    } = &core.annotations()[1].kind
    else {
        panic!("spotlight expected")
    };
    assert_eq!(
        (canvas_size.width, canvas_size.height, *darken_opacity),
        (200.0, 100.0, 76.0)
    );
}

/// Two overlapping rectangles, Select tool active.
fn with_rectangles() -> EditorCore {
    let mut core = editor(EditorTool::Rectangle);
    drag(&mut core, pt(10.0, 10.0), pt(60.0, 40.0));
    // Ctrl lets the second rectangle start on top of the first
    drag_with(&mut core, pt(40.0, 20.0), pt(90.0, 60.0), false, true);
    core.set_active_tool(EditorTool::Select);
    core
}

/// Covers: [F-ED-26]
/// Ports: R3-16 editor-core#14
#[test]
fn select_picks_topmost_drag_moves_without_history_click_deselects() {
    let mut core = with_rectangles();
    core.pointer_down(&PointerInput::at(pt(50.0, 30.0)));
    assert_eq!(core.selected_annotation().unwrap().id, "a2");
    core.pointer_move(&PointerInput::at(pt(60.0, 35.0)));
    core.pointer_up(&PointerInput::at(pt(60.0, 35.0)));
    assert_eq!(core.selected_annotation().unwrap().start_point, pt(50.0, 25.0));
    // Moving is not undoable: undo removes the second rectangle, not the move
    core.undo();
    assert_eq!(ids(&core), ["a1"]);
    click(&mut core, pt(190.0, 90.0));
    assert!(core.selected_annotation().is_none());
}

/// Covers: [F-ED-26]
/// Ports: R3-16 editor-core#15
#[test]
fn handles_resize_and_rotate_with_shift_snapping() {
    let mut core = with_rectangles();
    core.select(Some("a2"));
    core.pointer_down(&PointerInput::at(pt(90.0, 60.0)));
    core.pointer_move(&PointerInput::at(pt(110.0, 70.0)));
    core.pointer_up(&PointerInput::at(pt(110.0, 70.0)));
    assert_eq!(core.selected_annotation().unwrap().end_point, pt(110.0, 70.0));
    // The rotate handle sits 30 above the top centre: (75, 20 - 30)
    core.pointer_down(&PointerInput::at(pt(75.0, -10.0)));
    core.pointer_move(&input(pt(120.0, 40.0), true, false));
    core.pointer_up(&PointerInput::at(pt(120.0, 40.0)));
    assert_eq!(core.selected_annotation().unwrap().rotation_angle, 90.0);
    assert!(
        core.selection_handles()
            .iter()
            .any(|h| h.kind == HandleKind::Rotate)
    );
}

/// Covers: [F-ED-26]
/// Ports: R3-16 editor-core#16
#[test]
fn ctrl_with_a_drawing_tool_ignores_existing_annotations() {
    let mut core = with_rectangles();
    core.select(Some("a1"));
    core.set_active_tool(EditorTool::Rectangle);
    // The drag starts on a corner of a1 but Ctrl keeps it a draw
    drag_with(&mut core, pt(60.0, 40.0), pt(120.0, 90.0), false, true);
    assert_eq!(core.annotations().len(), 3);
    assert_eq!(core.annotations()[2].start_point, pt(60.0, 40.0));
}

/// Covers: [FS-14-07]
/// Ports: R3-16 editor-core#17
#[test]
fn keys_delete_undo_redo_duplicate_arrows_zorder_escape() {
    let mut core = with_rectangles();
    core.select(Some("a1"));
    assert!(core.key_down("Delete", KeyModifiers::default()));
    assert_eq!(ids(&core), ["a2"]);
    assert!(core.key_down("Z", mods(true, false, false)));
    assert_eq!(core.annotations().len(), 2);
    assert!(core.key_down("Y", mods(true, false, false)));
    assert_eq!(core.annotations().len(), 1);
    // Redo with Ctrl+Shift+Z
    core.undo();
    assert!(core.key_down("Z", mods(true, true, false)));
    assert_eq!(core.annotations().len(), 1);
    // Duplicate: 20 px offset, selected, undoable
    core.select(Some("a2"));
    assert!(core.key_down("D", mods(true, false, false)));
    assert_eq!(core.annotations().len(), 2);
    assert_eq!(core.selected_annotation().unwrap().start_point, pt(60.0, 40.0));
    // Arrows nudge by 1, Shift+arrow by 10
    core.key_down("Right", KeyModifiers::default());
    core.key_down("Down", mods(false, true, false));
    assert_eq!(core.selected_annotation().unwrap().start_point, pt(61.0, 50.0));
    // Ctrl+Arrow grows from the bottom-right corner, Alt+Arrow from the top-left corner
    let before = core.selected_annotation().unwrap().clone();
    core.key_down("Right", mods(true, false, false));
    assert_eq!(
        core.selected_annotation().unwrap().end_point.x,
        before.end_point.x + 1.0
    );
    assert_eq!(
        core.selected_annotation().unwrap().start_point,
        before.start_point
    );
    core.key_down("Down", mods(false, true, true));
    assert_eq!(
        core.selected_annotation().unwrap().start_point.y,
        before.start_point.y + 10.0
    );
    // Z order of the selected (topmost) annotation
    let selected = |c: &EditorCore| c.selected_annotation().unwrap().id.clone();
    core.key_down("End", KeyModifiers::default());
    assert_eq!(core.annotations()[0].id, selected(&core));
    core.key_down("PageUp", KeyModifiers::default());
    assert_eq!(core.annotations()[1].id, selected(&core));
    core.key_down("Home", KeyModifiers::default());
    assert_eq!(core.annotations()[1].id, selected(&core));
    core.key_down("PageDown", KeyModifiers::default());
    assert_eq!(core.annotations()[0].id, selected(&core));
    // Escape deselects
    assert!(core.key_down("Escape", KeyModifiers::default()));
    assert!(core.selected_annotation().is_none());
    // Shift+Delete clears everything and can be undone
    assert!(core.key_down("Delete", mods(false, true, false)));
    assert!(core.annotations().is_empty());
    core.undo();
    assert_eq!(core.annotations().len(), 2);
}

/// Covers: [F-ED-26]
/// Ports: R3-16 editor-core#18
#[test]
fn right_click_selects_and_asks_for_context_menu() {
    let mut core = with_rectangles();
    core.take_events();
    // A right button press, as the context menu trigger
    let right = |p: Pt| PointerInput {
        button: PointerButton::Right,
        ..PointerInput::at(p)
    };
    // First on a rectangle, then on empty canvas
    core.pointer_down(&right(pt(20.0, 15.0)));
    core.pointer_down(&right(pt(190.0, 90.0)));
    // One menu request per press, carrying the hit annotation if any
    let menus: Vec<Option<String>> = core
        .take_events()
        .into_iter()
        .filter_map(|e| {
            // Keep only the context menu requests
            if let EditorEvent::ContextMenuRequested { annotation, .. } = e {
                Some(annotation.map(|a| a.id))
            } else {
                None
            }
        })
        .collect();
    assert_eq!(menus, [Some("a1".to_string()), None]);
    assert_eq!(core.selected_annotation().unwrap().id, "a1");
}

/// Covers: [F-ED-26]
/// Ports: R3-16 editor-core#19
#[test]
fn line_handles_move_ends_and_bend_the_line() {
    let mut core = editor(EditorTool::Line);
    drag(&mut core, pt(10.0, 50.0), pt(110.0, 50.0));
    core.set_active_tool(EditorTool::Select);
    // A line shows its two ends and a centre handle
    let kinds: Vec<_> = core.selection_handles().iter().map(|h| h.kind).collect();
    assert_eq!(
        kinds,
        [
            HandleKind::SegmentStart,
            HandleKind::SegmentEnd,
            HandleKind::SegmentCenter
        ]
    );
    // Dragging the centre handle bends the line
    core.pointer_down(&PointerInput::at(pt(60.0, 50.0)));
    core.pointer_move(&PointerInput::at(pt(60.0, 20.0)));
    core.pointer_up(&PointerInput::at(pt(60.0, 20.0)));
    // The bend is stored as an activated curve point
    let Kind::Line {
        curve_point,
        curve_point_activated,
        ..
    } = core.selected_annotation().unwrap().kind
    else {
        panic!("line expected")
    };
    assert_eq!((curve_point, curve_point_activated), (pt(60.0, 20.0), true));
    // Dragging the end
    core.pointer_down(&PointerInput::at(pt(110.0, 50.0)));
    core.pointer_move(&PointerInput::at(pt(130.0, 70.0)));
    core.pointer_up(&PointerInput::at(pt(130.0, 70.0)));
    assert_eq!(core.selected_annotation().unwrap().end_point, pt(130.0, 70.0));
}

/// Covers: [F-ED-26]
/// Ports: R3-16 editor-core#20
#[test]
fn style_follows_the_tool_and_strength_is_clamped() {
    let mut core = editor(EditorTool::Rectangle);
    // Rectangle defaults
    assert_eq!(
        (core.style().selected_color.as_str(), core.style().stroke_width),
        ("#FFF23C3C", 4.0)
    );
    // Text brings its own thickness and font
    core.set_active_tool(EditorTool::Text);
    assert_eq!(
        (
            core.style().stroke_width,
            core.style().font_size,
            core.style().text_bold
        ),
        (8.0, 48.0, true)
    );
    core.set_active_tool(EditorTool::Magnify);
    assert_eq!(core.style().effect_strength, 2.0);
    // The strength is clamped to its maximum
    core.set_style(&StylePatch {
        effect_strength: Some(99.0),
        ..StylePatch::default()
    });
    assert_eq!(core.style().effect_strength, 10.0);
    // Switching tools reloads the tool's own strength
    core.set_active_tool(EditorTool::Blur);
    assert_eq!(core.style().effect_strength, 30.0);
}

/// Covers: [FS-14-07]
/// Ports: R3-16 editor-core#21
#[test]
fn toolbar_hotkeys_switch_tools_and_other_items_go_to_the_host() {
    let mut core = editor(EditorTool::Select);
    core.take_events();
    // A tool hotkey switches the tool
    assert!(core.key_down("R", KeyModifiers::default()));
    assert_eq!(core.active_tool(), EditorTool::Rectangle);
    // A custom toolbar rebinds Blur to X and adds Ctrl+B for Background
    let custom = create_toolbar_from_options(Some(&[
        ToolbarItemOptions {
            id: "Background".into(),
            begin_group: None,
            is_visible: true,
            hotkey: "Ctrl+B".into(),
        },
        ToolbarItemOptions {
            id: "Blur".into(),
            begin_group: None,
            is_visible: true,
            hotkey: "X".into(),
        },
    ]));
    core.set_toolbar(custom);
    core.take_events();
    // Ctrl+B is a host item, so it must be reported rather than switch a tool
    assert!(core.key_down("B", mods(true, false, false)));
    let requested: Vec<String> = core
        .take_events()
        .into_iter()
        .filter_map(|e| {
            // Keep only the toolbar item requests
            if let EditorEvent::ToolbarItemRequested(id) = e {
                Some(id)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(requested, ["Background"]);
    // The rebound tool hotkey still switches tools
    assert!(core.key_down("X", KeyModifiers::default()));
    assert_eq!(core.active_tool(), EditorTool::Blur);
}

/// Covers: [F-ED-27]
/// Ports: R3-16 editor-core#22
#[test]
fn quick_crop_crops_on_release_and_undo_restores() {
    let mut core = editor(EditorTool::Rectangle);
    drag(&mut core, pt(20.0, 20.0), pt(60.0, 50.0));
    drag(&mut core, pt(150.0, 70.0), pt(190.0, 95.0));
    core.set_active_tool(EditorTool::Crop);
    drag(&mut core, pt(10.0, 10.0), pt(110.0, 60.0));
    assert_eq!(core.canvas_size(), (100, 50));
    // The first rectangle moved by (-10, -10), the second lies outside and is gone
    let moved: Vec<_> = core
        .annotations()
        .iter()
        .map(|a| (a.start_point, a.end_point))
        .collect();
    assert_eq!(moved, [(pt(10.0, 10.0), pt(50.0, 40.0))]);
    core.undo();
    assert_eq!(core.canvas_size(), (200, 100));
    assert_eq!(core.annotations().len(), 2);
}

/// Covers: [F-ED-27]
/// Ports: R3-16 editor-core#23
#[test]
fn crop_session_handles_move_confirm_cancel_and_double_click() {
    let options = ImageEditorOptions {
        quick_crop: false,
        ..ImageEditorOptions::default()
    };
    let mut core = EditorCore::new(options);
    core.load_image(solid(200, 100, 255, 255, 255));
    core.set_active_tool(EditorTool::Crop);
    // A uniform picture has no content to trim, so the region is the whole picture
    click(&mut core, pt(100.0, 50.0));
    assert!(core.is_crop_active());
    assert_eq!(
        core.crop_overlay(),
        Some(RectXywh {
            x: 0.0,
            y: 0.0,
            width: 200.0,
            height: 100.0
        })
    );
    drag(&mut core, pt(0.0, 0.0), pt(20.0, 20.0));
    drag(&mut core, pt(200.0, 100.0), pt(100.0, 70.0));
    assert_eq!(
        core.crop_overlay(),
        Some(RectXywh {
            x: 20.0,
            y: 20.0,
            width: 80.0,
            height: 50.0
        })
    );
    // Moving by dragging inside
    drag(&mut core, pt(60.0, 45.0), pt(70.0, 50.0));
    assert_eq!(
        core.crop_overlay(),
        Some(RectXywh {
            x: 30.0,
            y: 25.0,
            width: 80.0,
            height: 50.0
        })
    );
    assert!(core.key_down("Return", KeyModifiers::default()));
    assert_eq!(core.canvas_size(), (80, 50));
    assert!(!core.is_crop_active());
    // Escape cancels an open session
    click(&mut core, pt(40.0, 25.0));
    assert!(core.is_crop_active());
    assert!(core.key_down("Escape", KeyModifiers::default()));
    assert!(core.crop_overlay().is_none());
    // A double click inside the region confirms it
    click(&mut core, pt(40.0, 25.0));
    core.pointer_down(&PointerInput {
        click_count: 2,
        ..PointerInput::at(pt(40.0, 25.0))
    });
    assert!(!core.is_crop_active());
}

/// Covers: [F-ED-27]
/// Ports: R3-16 editor-core#24
#[test]
fn quick_crop_discards_tiny_regions_and_right_click_cancels() {
    let mut core = editor(EditorTool::Crop);
    // A 2 x 2 drag is too small to open a crop
    drag(&mut core, pt(10.0, 10.0), pt(12.0, 12.0));
    assert!(!core.is_crop_active() && core.crop_overlay().is_none());
    assert_eq!(core.canvas_size().0, 200);
    core.pointer_down(&PointerInput::at(pt(10.0, 10.0)));
    core.pointer_move(&PointerInput::at(pt(60.0, 60.0)));
    let overlay = core.crop_overlay().unwrap();
    assert_eq!((overlay.width, overlay.height), (50.0, 50.0));
    // A right click aborts the half-drawn region
    core.pointer_down(&PointerInput {
        button: PointerButton::Right,
        ..PointerInput::at(pt(0.0, 0.0))
    });
    assert!(core.crop_overlay().is_none());
    core.pointer_up(&PointerInput::at(pt(60.0, 60.0)));
    assert_eq!(core.canvas_size().0, 200);
    // Shift draws a square
    core.pointer_down(&PointerInput::at(pt(100.0, 50.0)));
    core.pointer_move(&input(pt(130.0, 60.0), true, false));
    assert_eq!(
        core.crop_overlay(),
        Some(RectXywh {
            x: 100.0,
            y: 50.0,
            width: 30.0,
            height: 30.0
        })
    );
    assert!(core.cancel_crop());
}

/// Covers: [F-ED-27]
/// Ports: R3-16 editor-core#25
#[test]
fn cropping_to_the_full_picture_does_nothing() {
    let mut core = editor(EditorTool::Select);
    assert!(!core.crop(0, 0, 200, 100));
    assert!(!core.can_undo());
    assert!(!core.crop(10, 10, 0, 5));
}

/// Covers: [F-ED-27]
/// Ports: R3-16 editor-core#26
#[test]
fn cut_out_removes_the_dragged_strip() {
    let mut core = editor(EditorTool::Rectangle);
    // One rectangle right of the strip and one inside it
    drag(&mut core, pt(150.0, 20.0), pt(190.0, 60.0));
    drag(&mut core, pt(80.0, 20.0), pt(100.0, 60.0));
    core.set_active_tool(EditorTool::CutOut);
    // A mostly horizontal drag cuts columns 70..110
    core.pointer_down(&PointerInput::at(pt(70.0, 50.0)));
    core.pointer_move(&PointerInput::at(pt(110.0, 55.0)));
    let overlay = core.cut_out_overlay().unwrap();
    assert_eq!(
        (overlay.vertical, overlay.rect),
        (
            Some(true),
            RectXywh {
                x: 70.0,
                y: 0.0,
                width: 40.0,
                height: 100.0
            }
        )
    );
    core.pointer_up(&PointerInput::at(pt(110.0, 55.0)));
    // The picture lost 40 columns
    assert_eq!(core.canvas_size().0, 160);
    // The right rectangle shifts left by the strip, the inner one is gone
    let xs: Vec<_> = core
        .annotations()
        .iter()
        .map(|a| (a.start_point.x, a.end_point.x))
        .collect();
    assert_eq!(xs, [(110.0, 150.0)]);
    core.undo();
    assert_eq!(core.canvas_size().0, 200);
    assert_eq!(core.annotations().len(), 2);
}

/// Covers: [F-ED-27]
/// Ports: R3-16 editor-core#27
#[test]
fn small_cut_out_drag_keeps_square_preview_and_cuts_nothing() {
    let mut core = editor(EditorTool::CutOut);
    // A drag under the 30 px minimum previews a centred square
    core.pointer_down(&PointerInput::at(pt(50.0, 50.0)));
    core.pointer_move(&PointerInput::at(pt(53.0, 52.0)));
    let overlay = core.cut_out_overlay().unwrap();
    assert_eq!(
        (overlay.vertical, overlay.rect),
        (
            None,
            RectXywh {
                x: 35.0,
                y: 35.0,
                width: 30.0,
                height: 30.0
            }
        )
    );
    core.pointer_up(&PointerInput::at(pt(53.0, 52.0)));
    // Releasing cut nothing
    assert_eq!(core.canvas_size().0, 200);
}

/// An editor with one rectangle at (20,10)-(60,30).
fn with_rectangle() -> EditorCore {
    let mut core = editor(EditorTool::Rectangle);
    drag(&mut core, pt(20.0, 10.0), pt(60.0, 30.0));
    core
}

/// Covers: [F-ED-28]
/// Ports: R3-16 editor-core#29
#[test]
fn resize_scales_annotations_and_canvas_resize_shifts_them() {
    let mut core = with_rectangle();
    // Doubling the picture doubles the annotation geometry
    assert!(core.resize_image(400, 200));
    assert_eq!(core.canvas_size().0, 400);
    assert_eq!(
        (core.annotations()[0].start_point, core.annotations()[0].end_point),
        (pt(40.0, 20.0), pt(120.0, 60.0))
    );
    // Growing the canvas shifts annotations by the left/top margins
    assert!(core.resize_canvas(5, 6, 7, 8, [0, 0, 0, 0]));
    assert_eq!(core.canvas_size(), (414, 212));
    assert_eq!(core.annotations()[0].start_point, pt(48.0, 25.0));
    // Each undo reverts one of the two steps
    core.undo();
    assert_eq!(
        (core.canvas_size().0, core.annotations()[0].start_point),
        (400, pt(40.0, 20.0))
    );
    core.undo();
    assert_eq!(
        (core.canvas_size().0, core.annotations()[0].start_point),
        (200, pt(20.0, 10.0))
    );
    assert!(!core.resize_image(0, 10)); // A zero dimension is refused
}

/// Covers: [FS-14-06]
/// Ports: R3-16 editor-core#30
#[test]
fn rotate_and_flip_turn_picture_and_annotations() {
    let mut core = with_rectangle();
    // A quarter turn swaps the canvas sides and adds 90 degrees
    assert!(core.rotate_90_clockwise());
    assert_eq!(core.canvas_size(), (100, 200));
    let a = &core.annotations()[0];
    assert_eq!(
        (a.start_point, a.end_point, a.rotation_angle),
        (pt(90.0, 20.0), pt(70.0, 60.0), 90.0)
    );
    // The reverse turn returns to the original geometry
    assert!(core.rotate_90_counter_clockwise());
    let a = &core.annotations()[0];
    assert_eq!(
        (a.start_point, a.end_point, a.rotation_angle),
        (pt(20.0, 10.0), pt(60.0, 30.0), 0.0)
    );
    // A half turn mirrors both axes
    assert!(core.rotate_180());
    let a = &core.annotations()[0];
    assert_eq!(
        (a.start_point, a.end_point, a.rotation_angle),
        (pt(180.0, 90.0), pt(140.0, 70.0), 180.0)
    );
    // Flipping horizontally moves x back
    assert!(core.flip_horizontal());
    assert_eq!(
        (
            core.annotations()[0].start_point,
            core.annotations()[0].rotation_angle
        ),
        (pt(20.0, 90.0), 180.0)
    );
    assert!(core.flip_vertical());
    assert_eq!(
        (
            core.annotations()[0].start_point,
            core.annotations()[0].rotation_angle
        ),
        (pt(20.0, 10.0), 180.0)
    );
    core.undo();
    core.undo();
    assert_eq!(
        (
            core.annotations()[0].start_point,
            core.annotations()[0].rotation_angle
        ),
        (pt(180.0, 90.0), 180.0)
    );
}

/// Covers: [F-ED-28]
/// Ports: R3-16 editor-core#31
#[test]
fn custom_rotation_with_auto_resize_keeps_annotations_around_the_centre() {
    let mut core = with_rectangle();
    // Auto-resize swaps the canvas sides for a quarter turn
    assert!(core.rotate_custom_angle(90.0, true));
    assert_eq!(core.canvas_size(), (100, 200));
    let a = &core.annotations()[0];
    assert_eq!(a.rotation_angle, 90.0);
    assert!(((a.start_point.x + a.end_point.x) / 2.0 - 80.0).abs() < 1e-6);
    assert!(((a.start_point.y + a.end_point.y) / 2.0 - 40.0).abs() < 1e-6);
}

/// Covers: [F-ED-28]
/// Ports: R3-16 editor-core#32
#[test]
fn auto_crop_trims_and_flatten_replaces_the_picture() {
    let mut core = editor(EditorTool::Rectangle);
    let mut data = solid(200, 100, 255, 255, 255).into_data();
    // A black block at x 50..90, y 30..60
    for y in 30..60_usize {
        for x in 50..90_usize {
            data[(y * 200 + x) * 4..(y * 200 + x) * 4 + 3].fill(0);
        }
    }
    core.load_image(RgbaImage::new(200, 100, data).unwrap());
    drag(&mut core, pt(60.0, 40.0), pt(80.0, 50.0));
    assert!(core.auto_crop(10));
    assert_eq!(core.canvas_size(), (40, 30));
    assert_eq!(core.annotations()[0].start_point, pt(10.0, 10.0));
    assert!(core.flatten(solid(40, 30, 1, 2, 3)));
    assert_eq!(core.annotations().len(), 0);
    assert_eq!(px(core.source_image().unwrap(), 0, 0), [1, 2, 3, 255]);
    core.undo();
    assert_eq!(core.annotations().len(), 1);
    // Nothing to flatten without annotations
    let mut empty = editor(EditorTool::Select);
    assert!(!empty.flatten(solid(2, 2, 0, 0, 0)));
}

/// Covers: [F-ED-28]
/// Ports: R3-16 editor-core#33
#[test]
fn failing_operation_changes_nothing_and_same_picture_gets_a_copy() {
    let mut core = with_rectangle();
    let before = core.source_image().unwrap().clone();
    // A failure and an empty result record no step
    assert!(!core.apply_image_operation(|_| None, None, false));
    assert!(!core.apply_image_operation(|_| RgbaImage::new(0, 0, Vec::new()).ok(), None, false));
    assert_eq!(core.source_image().unwrap(), &before);
    // The same picture is a real operation with its own step
    assert!(core.apply_image_effect(|img| Some(img.clone())));
    assert_eq!(core.source_image().unwrap(), &before);
    // One undo undoes the effect, the next one removes the rectangle: the failures left nothing in between
    core.undo();
    assert_eq!(core.annotations().len(), 1);
    core.undo();
    assert!(core.annotations().is_empty());
}

/// Covers: [F-ED-28]
#[test]
fn unknown_effect_id_changes_nothing() {
    let mut core = with_rectangle();
    // Both apply and preview must refuse an id that is not registered
    assert!(!core.apply_effect_by_id("no_such_effect", &sx_sharex_json::Object::new()));
    assert!(
        core.preview_effect_by_id("no_such_effect", &sx_sharex_json::Object::new())
            .is_none()
    );
    let empty = EditorCore::new(ImageEditorOptions::default());
    assert!(
        empty
            .preview_effect_by_id("rotate_180", &sx_sharex_json::Object::new())
            .is_none()
    );
}

/// Covers: [F-ED-15]
/// Ports: R3-16 editor-core#34
#[test]
fn host_images_and_emoji_are_inserted_with_history_and_selection() {
    let mut core = editor(EditorTool::Image);
    core.take_events();
    // A click with the image tool asks the host for a picture
    core.pointer_down(&PointerInput::at(pt(100.0, 50.0)));
    assert!(core.take_events().contains(&EditorEvent::ImageRequested {
        point: pt(100.0, 50.0)
    }));
    let inserted = core.insert_image(solid(40, 20, 1, 2, 3), pt(100.0, 50.0), "");
    assert_eq!(
        (inserted.start_point, inserted.end_point),
        (pt(80.0, 40.0), pt(120.0, 60.0))
    );
    let emoji = core.insert_emoji("1F600", "grinning", None, None);
    assert_eq!(emoji.end_point.x - emoji.start_point.x, 160.0);
    assert_eq!(core.active_tool(), EditorTool::Select);
    assert_eq!(core.selected_annotation().unwrap().id, emoji.id);
    core.undo();
    assert_eq!(core.annotations().len(), 1);
}

/// Covers: [F-ED-29][FS-14-08]
/// Ports: R3-16 editor-core#35
#[test]
fn history_keeps_at_most_fifty_mementos() {
    let mut core = editor(EditorTool::Select);
    // One more annotation than the history limit allows
    for i in 0..=MAX_MEMENTOS {
        let mut a = create_annotation(AnnotationType::Rectangle, &format!("r{i}"));
        a.start_point = pt(i as f64, i as f64);
        a.end_point = pt(i as f64 + 5.0, i as f64 + 5.0);
        core.add_annotation(a);
    }
    assert_eq!(core.annotations().len(), 51);
    let mut undos = 0;
    // Undo until the history is exhausted, counting the steps
    while core.can_undo() {
        core.undo();
        undos += 1;
    }
    // Only the capped number of steps was remembered
    assert_eq!(undos, MAX_MEMENTOS);
    // The oldest annotation could not be undone
    assert_eq!(ids(&core), ["r0"]);
}

/// Covers: [F-ED-29][FS-14-08]
/// Ports: R3-16 editor-core#36
#[test]
fn history_keeps_at_most_five_picture_mementos() {
    let mut core = editor(EditorTool::Select);
    // One more picture change than the picture history keeps
    for _ in 0..=MAX_CANVAS_MEMENTOS {
        assert!(core.resize_canvas(1, 0, 0, 0, [0, 0, 0, 0]));
    }
    assert_eq!(core.canvas_size().1, 106);
    let mut undos = 0;
    // Undo until the picture history is exhausted
    while core.can_undo() {
        core.undo();
        undos += 1;
    }
    assert_eq!(undos, MAX_CANVAS_MEMENTOS);
    assert_eq!(core.canvas_size().1, 101);
}

/// Covers: [F-ED-29]
/// Ports: R3-16 editor-core#37
#[test]
fn new_action_after_undo_drops_redo_and_loading_resets_history() {
    let mut core = editor(EditorTool::Rectangle);
    drag(&mut core, pt(10.0, 10.0), pt(50.0, 50.0));
    core.undo();
    assert!(core.can_redo());
    // Drawing again after an undo discards the redo branch
    drag(&mut core, pt(20.0, 20.0), pt(60.0, 60.0));
    assert!(!core.can_redo());
    core.load_image(solid(10, 10, 0, 0, 0));
    assert!(!core.can_undo());
    assert!(core.annotations().is_empty());
}

/// Covers: [F-ED-29]
#[test]
fn tool_option_changes_are_saved_and_announced() {
    let mut core = editor(EditorTool::Rectangle);
    core.take_events();
    // A style change is persisted in the tool options
    core.change_style(&StylePatch {
        stroke_width: Some(9.0),
        ..StylePatch::default()
    });
    assert_eq!(core.tool_options().thickness, 9.0);
    assert!(
        core.take_events()
            .iter()
            .any(|e| matches!(e, EditorEvent::ToolOptionsChanged(_)))
    );
    core.add_recent_image_file("/a.png");
    assert_eq!(core.tool_options().recent_image_files, ["/a.png"]);
    core.take_events();
    // An empty path saves nothing
    core.add_recent_image_file("  ");
    assert!(core.take_events().is_empty());
    core.remove_recent_image_file("/missing.png");
    assert!(core.take_events().is_empty());
    core.remove_recent_image_file("/a.png");
    assert!(core.tool_options().recent_image_files.is_empty());
    core.change_effect_lists(Some(vec!["blur".into()]), None);
    assert_eq!(core.tool_options().recent_effects, ["blur"]);
}

/// Covers: [F-ED-29]
/// Ports: R3-16 tool-options#11
#[test]
fn cancel_interaction_drops_a_half_drawn_shape() {
    let mut core = editor(EditorTool::Rectangle);
    core.pointer_down(&PointerInput::at(pt(10.0, 10.0)));
    core.pointer_move(&PointerInput::at(pt(50.0, 50.0)));
    assert!(core.drawing_annotation().is_some());
    // Cancelling (e.g. Escape) discards the shape being drawn
    core.cancel_interaction();
    assert!(core.drawing_annotation().is_none());
    core.pointer_up(&PointerInput::at(pt(50.0, 50.0)));
    assert!(core.annotations().is_empty());
}

/// The options of the last `ToolOptionsChanged` event among `events`.
fn last_saved(events: &[EditorEvent]) -> Option<ImageEditorOptions> {
    // Walk from the newest event back to the first save
    events.iter().rev().find_map(|e| match e {
        EditorEvent::ToolOptionsChanged(o) => Some((**o).clone()),
        _ => None,
    })
}

/// A rectangle drawn with the Rectangle tool and selected with the Select tool.
fn with_selected_rectangle() -> EditorCore {
    let mut core = editor(EditorTool::Rectangle);
    drag(&mut core, pt(10.0, 10.0), pt(90.0, 90.0));
    // Switch to Select and pick the new rectangle by its id
    core.set_active_tool(EditorTool::Select);
    let id = core.annotations()[0].id.clone();
    core.select(Some(&id));
    core
}

/// Covers: [F-ED-29]
/// Ports: R3-16 tool-options#6
#[test]
fn a_style_change_updates_the_selection_without_history_and_is_saved() {
    let mut core = with_selected_rectangle();
    core.take_events();
    core.change_style(&StylePatch {
        selected_color: Some("#00FF00".into()),
        stroke_width: Some(10.0),
        border_style: Some(sx_annotations::BorderStyle::Dash),
        ..StylePatch::default()
    });
    // The selected rectangle takes the style
    let rect = &core.annotations()[0];
    assert_eq!((rect.stroke_color.as_str(), rect.stroke_width), ("#00FF00", 10.0));
    // The options are saved with the same values
    let saved = last_saved(&core.take_events()).unwrap();
    assert_eq!(
        (saved.border_color_hex.as_str(), saved.thickness),
        ("#00FF00", 10.0)
    );
    assert_eq!(saved.border_style, sx_annotations::BorderStyle::Dash);
    // The style edit made no step of its own: one undo removes the rectangle
    core.undo();
    assert!(core.annotations().is_empty());
}

/// Covers: [F-ED-29]
/// Ports: R3-16 tool-options#7
#[test]
fn with_a_drawing_tool_and_no_selection_only_the_style_and_options_change() {
    let mut core = editor(EditorTool::Blur);
    core.take_events();
    core.change_style(&StylePatch {
        effect_strength: Some(120.0),
        ..StylePatch::default()
    });
    // The strength lands in the blur option and the history stays empty
    assert_eq!(last_saved(&core.take_events()).unwrap().blur_strength, 120.0);
    assert!(!core.can_undo());
}

/// Covers: [F-ED-29]
/// Ports: R3-16 tool-options#10
#[test]
fn shadow_changes_reach_the_selection_and_the_saved_options() {
    let mut core = with_selected_rectangle();
    core.take_events();
    core.change_shadow(&sx_editor_core::ShadowPatch {
        color: Some("#80112233".into()),
        blur_radius: Some(20.0),
        opacity: Some(0.5),
        offset_x: Some(-5.0),
        offset_y: Some(7.0),
    });
    let rect = &core.annotations()[0];
    assert_eq!(
        (
            rect.shadow_color.as_str(),
            rect.shadow_blur_radius,
            rect.shadow_opacity,
            rect.shadow_offset_x,
            rect.shadow_offset_y
        ),
        ("#80112233", 20.0, 0.5, -5.0, 7.0)
    );
    // The same five values are saved
    let o = last_saved(&core.take_events()).unwrap();
    assert_eq!(
        (
            o.shadow_color_hex.as_str(),
            o.shadow_blur_radius,
            o.shadow_opacity,
            o.shadow_offset_x,
            o.shadow_offset_y
        ),
        ("#80112233", 20.0, 0.5, -5.0, 7.0)
    );
    // The toolbar items are exposed for the host to draw
    let toolbar: Vec<String> = core
        .toolbar_items()
        .iter()
        .take(3)
        .map(|i| i.id.clone())
        .collect();
    assert_eq!(toolbar, ["File", "Select", "Rectangle"]);
}

/// Covers: [F-ED-29]
/// Ports: R3-16 tool-options#12
#[test]
fn background_changes_save_their_keys_and_the_ratio_stays_in_the_editor() {
    let mut core = EditorCore::new(ImageEditorOptions::default());
    core.change_background(&sx_editor_core::BackgroundPatch {
        margin: Some(10.0),
        padding: Some(20.0),
        smart_padding: Some(false),
        rounded_corner: Some(5.0),
        shadow_radius: Some(7.0),
        background_type: Some("Gradient".into()),
        gradient_color1_hex: Some("#FF112233".into()),
        gradient_color2_hex: Some("#FF445566".into()),
        color_hex: Some("#FF778899".into()),
        image_path: Some("/bg.png".into()),
        output_ratio: Some("16:9".into()),
    });
    let events = core.take_events();
    let o = last_saved(&events).unwrap();
    assert_eq!(
        (
            o.background_margin,
            o.background_padding,
            o.background_smart_padding,
            o.background_rounded_corner,
            o.background_shadow_radius
        ),
        (10.0, 20.0, false, 5.0, 7.0)
    );
    assert_eq!(
        (
            o.background_type.as_str(),
            o.background_gradient_color1_hex.as_str(),
            o.background_gradient_color2_hex.as_str()
        ),
        ("Gradient", "#FF112233", "#FF445566")
    );
    assert_eq!(
        (o.background_color_hex.as_str(), o.background_image_path.as_str()),
        ("#FF778899", "/bg.png")
    );
    assert_eq!(core.background_ratio(), "16:9");
    // The ratio alone saves once more and leaves the margin as it was
    core.change_background(&sx_editor_core::BackgroundPatch {
        output_ratio: Some("1:1".into()),
        ..sx_editor_core::BackgroundPatch::default()
    });
    let again = core.take_events();
    assert_eq!(
        again
            .iter()
            .filter(|e| matches!(e, EditorEvent::ToolOptionsChanged(_)))
            .count(),
        1
    );
    assert_eq!(last_saved(&again).unwrap().background_margin, 10.0);
}

/// Covers: [F-ED-27]
/// Ports: R3-16 effects-browser#4
#[test]
fn quick_effects_and_operation_effects_exist_in_the_catalog() {
    let catalog = sx_effects::effect_catalog();
    // Every quick effect id resolves in the catalog
    let missing_quick: Vec<&str> = sx_editor_core::QUICK_EFFECT_IDS
        .iter()
        .copied()
        .filter(|id| catalog.get(id).is_none())
        .collect();
    assert!(missing_quick.is_empty(), "missing: {missing_quick:?}");
    // So does every operation effect id
    let missing_ops: Vec<&str> = sx_editor_core::OPERATION_EFFECTS
        .iter()
        .map(|(id, _)| *id)
        .filter(|id| catalog.get(id).is_none())
        .collect();
    assert!(missing_ops.is_empty(), "missing: {missing_ops:?}");
}

/// Covers: [F-ED-27]
/// Ports: R3-16 effects-browser#5
#[test]
fn apply_is_one_undoable_step_preview_changes_nothing_and_lists_are_saved() {
    let mut core = EditorCore::new(ImageEditorOptions::default());
    core.load_image(solid(4, 4, 200, 200, 200));
    core.take_events();
    let values = sx_sharex_json::Object::new();
    // A preview returns the inverted picture and leaves the editor alone
    let preview = core.preview_effect_by_id("invert", &values).unwrap();
    assert_eq!(preview.data()[0], 55);
    assert_eq!(core.source_image().unwrap().data()[0], 200);
    assert!(!core.can_undo());
    // Applying changes the picture as one undoable step
    assert!(core.apply_effect_by_id("invert", &values));
    assert_eq!(core.source_image().unwrap().data()[0], 55);
    assert!(core.can_undo());
    core.undo();
    assert_eq!(core.source_image().unwrap().data()[0], 200);
    // The recent and favourite lists are saved as options
    core.take_events();
    core.change_effect_lists(
        Some(vec!["invert".into()]),
        Some(vec!["sepia".into(), "invert".into()]),
    );
    let saved = last_saved(&core.take_events()).unwrap();
    assert_eq!(saved.recent_effects, ["invert"]);
    assert_eq!(saved.favorite_effects, ["sepia", "invert"]);
    // New options favour the resize operation, and an empty editor previews nothing
    assert!(
        ImageEditorOptions::default()
            .favorite_effects
            .iter()
            .any(|e| e == "resize_image")
    );
    assert!(
        EditorCore::new(ImageEditorOptions::default())
            .preview_effect_by_id("invert", &values)
            .is_none()
    );
}

/// The shadow numbers (blur, opacity, offset x, offset y) of a rectangle drawn with the shadow on and these saved options.
fn drawn_shadow(
    blur: Option<f64>,
    opacity: Option<f64>,
    x: Option<f64>,
    y: Option<f64>,
) -> (f64, f64, f64, f64) {
    let mut options = ImageEditorOptions::default();
    // Only the values a saved file carries override the defaults
    if let (Some(b), Some(o), Some(x), Some(y)) = (blur, opacity, x, y) {
        options.shadow_blur_radius = b;
        options.shadow_opacity = o;
        options.shadow_offset_x = x;
        options.shadow_offset_y = y;
    }
    let mut core = EditorCore::new(options);
    core.load_image(solid(200, 100, 255, 255, 255));
    core.set_active_tool(EditorTool::Rectangle);
    // New annotations get a shadow, then one is drawn
    core.change_style(&StylePatch {
        shadow_enabled: Some(true),
        ..StylePatch::default()
    });
    drag(&mut core, pt(10.0, 10.0), pt(90.0, 90.0));
    let a = &core.annotations()[0];
    (
        a.shadow_blur_radius,
        a.shadow_opacity,
        a.shadow_offset_x,
        a.shadow_offset_y,
    )
}

/// Covers: [F-ED-29]
/// Ports: R3-16 tool-options#14
#[test]
fn new_settings_start_with_a_subtler_shadow_and_untouched_old_values_move_over() {
    // 1. The defaults are the subtler look
    assert_eq!(drawn_shadow(None, None, None, None), (2.0, 0.6, 1.0, 1.0));
    // 2. A file saved with the original's untouched values takes the subtler look
    assert_eq!(
        drawn_shadow(Some(4.0), Some(1.0), Some(3.0), Some(3.0)),
        (2.0, 0.6, 1.0, 1.0)
    );
    // 3. Any value the user changed is respected
    assert_eq!(
        drawn_shadow(Some(8.0), Some(1.0), Some(3.0), Some(3.0)),
        (8.0, 1.0, 3.0, 3.0)
    );
}

mod proptests {
    use super::*;
    use proptest::prelude::*;

    /// One scripted action of the state machine.
    #[derive(Debug, Clone)]
    enum Step {
        Down(f64, f64, bool),
        Move(f64, f64, bool),
        Up(f64, f64),
        Tool(usize),
        Undo,
        Redo,
        Delete,
    }

    fn step() -> impl Strategy<Value = Step> {
        prop_oneof![
            (-20.0..220.0, -20.0..120.0, any::<bool>()).prop_map(|(x, y, c)| Step::Down(x, y, c)),
            (-20.0..220.0, -20.0..120.0, any::<bool>()).prop_map(|(x, y, s)| Step::Move(x, y, s)),
            (-20.0..220.0, -20.0..120.0).prop_map(|(x, y)| Step::Up(x, y)),
            (0..20_usize).prop_map(Step::Tool),
            Just(Step::Undo),
            Just(Step::Redo),
            Just(Step::Delete),
        ]
    }

    proptest! {
        /// Covers: [F-ED-26] — any pointer / key script keeps the selection inside the list and never panics.
        #[test]
        fn random_scripts_keep_the_selection_valid(steps in proptest::collection::vec(step(), 0..60)) {
            let mut core = editor(EditorTool::Select);
            for s in steps {
                match s {
                    Step::Down(x, y, ctrl) => core.pointer_down(&input(pt(x, y), false, ctrl)),
                    Step::Move(x, y, shift) => core.pointer_move(&input(pt(x, y), shift, false)),
                    Step::Up(x, y) => core.pointer_up(&PointerInput::at(pt(x, y))),
                    Step::Tool(i) => core.set_active_tool(sx_editor_core::ALL_TOOLS[i]),
                    Step::Undo => core.undo(),
                    Step::Redo => core.redo(),
                    Step::Delete => { core.key_down("Delete", KeyModifiers::default()); }
                }
                // The selected annotation, when any, is in the list; the picture never becomes empty
                if let Some(selected) = core.selected_annotation() {
                    prop_assert!(core.annotations().iter().any(|a| a.id == selected.id));
                }
                prop_assert!(core.canvas_size().0 > 0 && core.canvas_size().1 > 0);
            }
        }

        /// Covers: [F-ED-29] — a drawn rectangle is undone and redone to the identical list.
        #[test]
        fn undo_redo_round_trips(x in 0.0..150.0_f64, y in 0.0..60.0_f64, w in 6.0..40.0_f64, h in 6.0..40.0_f64) {
            let mut core = editor(EditorTool::Rectangle);
            drag(&mut core, pt(x, y), pt(x + w, y + h));
            let drawn = core.annotations().to_vec();
            core.undo();
            prop_assert!(core.annotations().is_empty());
            core.redo();
            prop_assert_eq!(core.annotations(), drawn.as_slice());
        }
    }
}
