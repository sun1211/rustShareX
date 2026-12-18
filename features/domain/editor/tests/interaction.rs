//! The canvas interaction model, egui-free. Ported from `$TS packages/ui-dom/test/editor-canvas.test.tsx` (mount, fit,
//! pointer, wheel, pan, keys, view shortcuts, context menu).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::float_cmp)]

use sx_editor_core::{EditorTool, PointerButton};
use sx_feature_editor::state::{CanvasEvent, EditorState, Mods};
use sx_feature_editor::viewport::{Pt, Size};
use sx_raster::RgbaImage;

/// A state with a loaded `w`x`h` picture in an 800x600 view.
fn mounted(w: u32, h: u32, mac: bool) -> EditorState {
    let mut state = EditorState::new(mac, 1.0, false);
    state.resize(Size {
        width: 800.0,
        height: 600.0,
    });
    state.load_picture(RgbaImage::new(w, h, vec![255; (w * h * 4) as usize]).unwrap());
    state
}

const fn at(x: f64, y: f64) -> Pt {
    Pt { x, y }
}

const NONE: Mods = Mods {
    shift: false,
    ctrl: false,
    alt: false,
    meta: false,
};

fn press(state: &mut EditorState, x: f64, y: f64, button: PointerButton) {
    state.handle(
        &CanvasEvent::Press {
            pos: at(x, y),
            button,
            time: 0.0,
            detail: 0,
            mods: NONE,
        },
        0.0,
    );
}
fn mv(state: &mut EditorState, x: f64, y: f64) {
    state.handle(
        &CanvasEvent::Move {
            pos: at(x, y),
            mods: NONE,
        },
        0.0,
    );
}
fn release(state: &mut EditorState, x: f64, y: f64, button: PointerButton) {
    state.handle(
        &CanvasEvent::Release {
            pos: at(x, y),
            button,
            mods: NONE,
        },
        0.0,
    );
}
fn key(state: &mut EditorState, code: &str, mods: Mods) -> bool {
    state.handle(
        &CanvasEvent::KeyDown {
            code: code.to_owned(),
            mods,
        },
        0.0,
    )
}

/// Covers: [F-ED-28][S-ED-01] fits a large image on open; a small image stays at 100% and centered
#[test]
fn opens_fitted_or_centered() {
    // Both sizes are fitted on open
    let big = mounted(2000, 1500, false);
    assert!(big.viewport().zoom < 0.5);
    let small = mounted(400, 300, false);
    let v = small.viewport();
    assert_eq!((v.zoom, v.offset_x, v.offset_y), (1.0, 200.0, 150.0));
}

/// Covers: [F-ED-28][S-ED-01] pointer events reach the editor in image coordinates (drawing a rectangle)
#[test]
fn pointer_events_arrive_in_image_coordinates() {
    let mut state = mounted(400, 300, false);
    state.core.set_active_tool(EditorTool::Rectangle);
    // The image starts at (200,150) on screen at 100%: screen (300,250)->(500,400) is image (100,100)->(300,250)
    press(&mut state, 300.0, 250.0, PointerButton::Left);
    mv(&mut state, 400.0, 300.0);
    mv(&mut state, 500.0, 400.0);
    release(&mut state, 500.0, 400.0, PointerButton::Left);
    assert_eq!(state.core.annotations().len(), 1);
    let rect = &state.core.annotations()[0];
    assert_eq!(
        (
            rect.start_point.x,
            rect.start_point.y,
            rect.end_point.x,
            rect.end_point.y
        ),
        (100.0, 100.0, 300.0, 250.0)
    );
}

/// Covers: [F-ED-28][S-ED-01] the wheel zooms around the pointer (the image point under it stays put)
#[test]
fn wheel_zooms_around_the_pointer() {
    // Zoom in at the center of the canvas
    let mut state = mounted(400, 300, false);
    state.handle(
        &CanvasEvent::Wheel {
            pos: at(400.0, 300.0),
            delta_y: -100.0,
            pinch: false,
        },
        0.0,
    );
    let v = state.viewport();
    assert!(v.zoom > 1.0);
    assert_eq!(((400.0_f64 - v.offset_x) / v.zoom).round(), 200.0);
    assert_eq!(((300.0_f64 - v.offset_y) / v.zoom).round(), 150.0);
}

/// Covers: [F-ED-28][S-ED-01] Space-drag and the middle button pan without drawing
#[test]
fn space_drag_and_middle_button_pan_without_drawing() {
    // Space-drag first, then the middle button, both without drawing
    let mut state = mounted(400, 300, false);
    state.core.set_active_tool(EditorTool::Rectangle);
    let before = state.viewport().offset_x;
    state.handle(
        &CanvasEvent::KeyDown {
            code: "Space".into(),
            mods: NONE,
        },
        0.0,
    );
    press(&mut state, 300.0, 300.0, PointerButton::Left);
    mv(&mut state, 330.0, 310.0);
    release(&mut state, 330.0, 310.0, PointerButton::Left);
    state.handle(&CanvasEvent::KeyUp { code: "Space".into() }, 0.0);
    assert_eq!(
        (state.viewport().offset_x - before, state.core.annotations().len()),
        (30.0, 0)
    );
    // The middle button pans as well
    press(&mut state, 100.0, 100.0, PointerButton::Middle);
    mv(&mut state, 90.0, 100.0);
    release(&mut state, 90.0, 100.0, PointerButton::Middle);
    assert_eq!(state.viewport().offset_x - before, 20.0);
}

/// Covers: [F-ED-28][S-ED-01] Delete removes the selection, Ctrl+Z undoes; the command key plays Ctrl on macOS
#[test]
fn keys_go_to_the_editor_and_command_plays_ctrl_on_mac() {
    // Draw, delete, then undo with the platform modifier
    let mut state = mounted(400, 300, true);
    state.core.set_active_tool(EditorTool::Rectangle);
    press(&mut state, 300.0, 250.0, PointerButton::Left);
    mv(&mut state, 400.0, 350.0);
    release(&mut state, 400.0, 350.0, PointerButton::Left);
    state.core.set_active_tool(EditorTool::Select);
    let id = state.core.annotations()[0].id.clone();
    state.core.select(Some(&id));
    key(&mut state, "Delete", NONE);
    assert_eq!(state.core.annotations().len(), 0);
    key(&mut state, "KeyZ", Mods { meta: true, ..NONE });
    assert_eq!(state.core.annotations().len(), 1);
    // Control alone also reaches the editor, so Ctrl+Y redoes
    key(&mut state, "KeyY", Mods { ctrl: true, ..NONE });
    assert_eq!(state.core.annotations().len(), 0);
}

/// Covers: [F-ED-28][S-ED-01] tool hotkeys switch the tool; unknown keys are left alone
#[test]
fn tool_hotkeys_switch_the_tool_and_unknown_keys_pass() {
    let mut state = mounted(400, 300, false);
    assert!(key(&mut state, "KeyR", NONE));
    assert_eq!(state.core.active_tool(), EditorTool::Rectangle);
    assert!(!key(&mut state, "F20", NONE));
}

/// Covers: [F-ED-28][S-ED-01] Ctrl+0 resets, Ctrl+Alt+0 fits, Ctrl+1 is 100%, Ctrl+plus zooms in
#[test]
fn view_shortcuts() {
    // Each shortcut changes the zoom
    let mut state = mounted(2000, 1500, false);
    let ctrl = Mods { ctrl: true, ..NONE };
    key(&mut state, "Digit1", ctrl);
    assert_eq!(state.viewport().zoom, 1.0);
    key(&mut state, "Equal", ctrl);
    assert!((state.viewport().zoom - 1.1).abs() < 1e-9);
    key(&mut state, "Digit0", Mods { alt: true, ..ctrl });
    assert!(state.viewport().zoom < 0.5);
    key(&mut state, "Digit0", ctrl);
    assert_eq!(state.viewport().zoom, 1.0);
    state.fit();
    assert!(state.viewport().zoom < 0.5);
}

/// Covers: [F-ED-01][S-SET-01] ZoomToFitOnOpen: on, a picture bigger than the view opens fitted; off, at 100% centred; a picture
/// that fits opens at 100% either way
/// Ported: `$TS` `editor-canvas.tsx` (`zoomToFitOnOpen ? fitViewport : actualSize`), whatever comes first, the picture or the size.
#[test]
fn the_open_zoom_follows_zoom_to_fit_on_open() {
    // One row per (fit on open, picture size, size known before the picture) with the zoom it opens at (None: below 100%)
    for (fit_on_open, (w, h), size_first, native) in [
        (true, (1600, 1200), true, false),
        (true, (1600, 1200), false, false),
        (false, (1600, 1200), true, true),
        (false, (1600, 1200), false, true),
        (true, (400, 300), true, true),
        (false, (400, 300), true, true),
        (false, (400, 300), false, true),
    ] {
        let mut state = EditorState::new(false, 1.0, false);
        state.zoom_to_fit_on_open = fit_on_open;
        let view = Size {
            width: 800.0,
            height: 600.0,
        };
        let picture = RgbaImage::new(w, h, vec![255; (w * h * 4) as usize]).unwrap();
        // The view and the picture arrive in either order
        if size_first {
            state.resize(view);
            state.load_picture(picture);
        } else {
            state.load_picture(picture);
            state.resize(view);
        }
        let label = format!("fit_on_open={fit_on_open} {w}x{h} size_first={size_first}");
        // 100% shows one pixel per pixel; a fit of 1600x1200 into 800x600 is below it
        assert_eq!(state.viewport().zoom == 1.0, native, "{label}");
        // 100% is centred: the picture's middle is the view's middle
        if native {
            let centred = (800.0 - f64::from(w)) / 2.0;
            assert_eq!(state.viewport().offset_x, centred, "{label}");
        }
    }
}

/// Covers: [F-ED-24][S-ED-01] a right click asks for the context menu where it was pressed; a loaded picture is clean
#[test]
fn right_click_opens_the_menu_and_a_change_makes_the_document_dirty() {
    // Menu first, then a change that makes the document dirty
    let mut state = mounted(400, 300, false);
    assert!(state.menu_at().is_none());
    press(&mut state, 250.0, 200.0, PointerButton::Right);
    release(&mut state, 250.0, 200.0, PointerButton::Right);
    assert_eq!(state.menu_at(), Some(at(250.0, 200.0)));
    state.close_menu();
    assert!(state.menu_at().is_none());
    // Drawing makes it dirty
    assert!(!state.is_dirty());
    state.core.set_active_tool(EditorTool::Rectangle);
    press(&mut state, 300.0, 250.0, PointerButton::Left);
    mv(&mut state, 400.0, 350.0);
    release(&mut state, 400.0, 350.0, PointerButton::Left);
    assert!(state.is_dirty());
}

/// Covers: [UI-S-09-19][S-ED-01] while the user has not zoomed or panned, a resized canvas re-centres the picture (`$TS`
/// `editor-canvas.tsx:248`); after a zoom or pan it keeps its distance from the middle of the canvas, so a picture that was
/// centred stays centred when the window is maximized or restored (owner request; flow X18). *Actual size* follows again.
#[test]
fn a_resized_canvas_keeps_the_picture_in_the_middle() {
    let size = |width: f64, height: f64| sx_feature_editor::viewport::Size { width, height };
    let mut state = sx_feature_editor::state::EditorState::new(false, 1.0, false);
    state.resize(size(1000.0, 800.0));
    state.load_picture(sx_raster::RgbaImage::new(400, 300, vec![255; 400 * 300 * 4]).unwrap());
    // A smaller canvas: the picture stays at 100 % in the middle
    state.resize(size(1000.0, 600.0));
    let offset = |s: &sx_feature_editor::state::EditorState| (s.viewport().offset_x, s.viewport().offset_y);
    assert_eq!(offset(&state), (300.0, 150.0));
    // A zoom is the user's own view: the zoom stays and the picture stays in the middle of the new canvas
    state.zoom_by(2.0);
    state.resize(size(900.0, 500.0));
    assert_eq!(state.viewport().zoom, 2.0);
    assert_eq!(offset(&state), (50.0, -50.0));
    // A picture panned 120 px right and 30 px down keeps that distance from the middle while the canvas grows and shrinks
    state.handle(
        &sx_feature_editor::state::CanvasEvent::KeyDown {
            code: "Space".into(),
            mods: NONE,
        },
        0.0,
    );
    press(&mut state, 100.0, 100.0, PointerButton::Left);
    mv(&mut state, 220.0, 130.0);
    release(&mut state, 220.0, 130.0, PointerButton::Left);
    assert_eq!(offset(&state), (170.0, -20.0));
    state.resize(size(1300.0, 700.0));
    assert_eq!(offset(&state), (370.0, 80.0));
    // Actual size is an automatic layout again
    state.actual();
    state.resize(size(1200.0, 700.0));
    assert_eq!(offset(&state), (400.0, 200.0));
}
