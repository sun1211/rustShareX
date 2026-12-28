//! The crop tool through the editor state and its overlay. Ported from `$TS packages/core/test/editor/editor-core.test.ts`.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::float_cmp)]

use sx_annotations::pt;
use sx_editor_core::{EditorTool, ImageEditorOptions, PointerButton};
use sx_feature_editor::overlay::crop_overlay_screen;
use sx_feature_editor::state::{CanvasEvent, EditorState, Mods};
use sx_feature_editor::viewport::{Pt, Size, image_to_screen};
use sx_raster::RgbaImage;

/// A state with a white `w` x `h` picture and a roomy view, at 100%.
fn state_with(w: u32, h: u32, quick_crop: bool) -> EditorState {
    // Quick crop is the only option the tests vary
    let options = ImageEditorOptions {
        quick_crop,
        ..ImageEditorOptions::default()
    };
    let mut state = EditorState::with_options(false, 1.0, false, options);
    state.resize(Size {
        width: 800.0,
        height: 600.0,
    });
    // A white picture shown at its real size
    state.load_picture(RgbaImage::new(w, h, vec![255; (w * h * 4) as usize]).unwrap());
    state.zoom_to(1.0);
    state
}

/// Drags in image coordinates through the canvas events.
fn drag(state: &mut EditorState, from: Pt, to: Pt) {
    // Both ends go through the viewport so the events are real screen points
    let vp = state.viewport();
    let (a, b) = (image_to_screen(vp, from), image_to_screen(vp, to));
    let mods = Mods::default();
    state.handle(
        &CanvasEvent::Press {
            pos: a,
            button: PointerButton::Left,
            time: 0.0,
            detail: 1,
            mods,
        },
        0.0,
    );
    state.handle(&CanvasEvent::Move { pos: b, mods }, 1.0);
    state.handle(
        &CanvasEvent::Release {
            pos: b,
            button: PointerButton::Left,
            mods,
        },
        2.0,
    );
}

/// A key press without modifiers.
fn key(state: &mut EditorState, code: &str) -> bool {
    state.handle(
        &CanvasEvent::KeyDown {
            code: code.to_owned(),
            mods: Mods::default(),
        },
        3.0,
    )
}

fn p(x: f64, y: f64) -> Pt {
    Pt { x, y }
}

/// Covers: [F-ED-17] quick crop crops as soon as the region is drawn; annotations shift or vanish; undo restores both
#[test]
fn quick_crop_crops_on_release_and_undo_restores() {
    let mut state = state_with(200, 100, true);
    state.core.set_active_tool(EditorTool::Rectangle);
    drag(&mut state, p(20.0, 20.0), p(60.0, 50.0));
    drag(&mut state, p(150.0, 70.0), p(190.0, 95.0));
    state.core.set_active_tool(EditorTool::Crop);
    drag(&mut state, p(10.0, 10.0), p(110.0, 60.0));
    assert_eq!(state.core.canvas_size(), (100, 50));
    // The first rectangle moved by (-10, -10); the second lay outside and is gone
    let kept: Vec<_> = state
        .core
        .annotations()
        .iter()
        .map(|a| (a.start_point, a.end_point))
        .collect();
    assert_eq!(kept, [(pt(10.0, 10.0), pt(50.0, 40.0))]);
    state.core.undo();
    assert_eq!(state.core.canvas_size(), (200, 100));
    assert_eq!(state.core.annotations().len(), 2);
}

/// Covers: [F-ED-17] without quick crop the region shows on screen, handles resize it, Enter confirms, Escape cancels
#[test]
fn crop_overlay_follows_the_session_and_keys_confirm_or_cancel() {
    let mut state = state_with(200, 100, false);
    state.core.set_active_tool(EditorTool::Crop);
    // No session, no overlay
    assert!(crop_overlay_screen(&state).is_none());
    drag(&mut state, p(100.0, 50.0), p(100.0, 50.0));
    let overlay = crop_overlay_screen(&state).unwrap();
    // A uniform picture has nothing to trim: the region is the whole picture, on screen at the viewport origin
    let origin = image_to_screen(state.viewport(), p(0.0, 0.0));
    assert_eq!(
        (
            overlay.rect.x,
            overlay.rect.y,
            overlay.rect.width,
            overlay.rect.height
        ),
        (origin.x, origin.y, 200.0, 100.0)
    );
    assert_eq!(overlay.handles.len(), 8);
    // Drag the top-left handle in, then the bottom-right handle in, then move by dragging inside
    drag(&mut state, p(0.0, 0.0), p(20.0, 20.0));
    drag(&mut state, p(200.0, 100.0), p(100.0, 70.0));
    drag(&mut state, p(60.0, 45.0), p(70.0, 50.0));
    let moved = state.core.crop_overlay().unwrap();
    assert_eq!(
        (moved.x, moved.y, moved.width, moved.height),
        (30.0, 25.0, 80.0, 50.0)
    );
    // Enter confirms the crop
    assert!(key(&mut state, "Enter"));
    assert_eq!(state.core.canvas_size(), (80, 50));
    assert!(crop_overlay_screen(&state).is_none());
    // Escape cancels a new session
    drag(&mut state, p(40.0, 25.0), p(40.0, 25.0));
    assert!(crop_overlay_screen(&state).is_some());
    assert!(key(&mut state, "Escape"));
    assert!(crop_overlay_screen(&state).is_none());
    assert_eq!(state.core.canvas_size(), (80, 50));
}
