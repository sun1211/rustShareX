//! The image operations and their dialogs. Ported from `$TS packages/ui-dom/test/editor-operations.test.tsx` and
//! `editor-operations-panel.test.tsx` (the panel's behaviour as the pure runner; the screens are in `operations_ui.rs`).
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::float_cmp)]

use sx_annotations::Pt;
use sx_editor_core::{EditorCore, EditorTool, ImageEditorOptions, PointerInput};
use sx_feature_editor::operations::{
    Draft, IMAGE_OPERATIONS, OperationId, OperationParams, OperationRunner, height_for_width,
    operation_notice, run_operation, width_for_height,
};
use sx_raster::RgbaImage;

/// A 40×20 picture: left half red, right half blue.
fn picture() -> RgbaImage {
    let mut data = Vec::with_capacity(40 * 20 * 4);
    // Fill the halves
    for _y in 0..20 {
        for x in 0..40 {
            // Left half red, right half blue
            data.extend_from_slice(if x < 20 {
                &[255, 0, 0, 255]
            } else {
                &[0, 0, 255, 255]
            });
        }
    }
    RgbaImage::new(40, 20, data).unwrap()
}

fn make() -> EditorCore {
    let mut core = EditorCore::new(ImageEditorOptions::default());
    core.load_image(picture());
    core
}

fn no_compose() -> Option<RgbaImage> {
    None
}

fn pixel(core: &EditorCore, x: u32, y: u32) -> [u8; 4] {
    let image = core.source_image().unwrap();
    let at = ((y * image.width() + x) * 4) as usize;
    image.data()[at..at + 4].try_into().unwrap()
}

fn drag(core: &mut EditorCore, from: (f64, f64), to: (f64, f64)) {
    core.set_active_tool(EditorTool::Rectangle);
    core.pointer_down(&PointerInput::at(Pt { x: from.0, y: from.1 }));
    core.pointer_move(&PointerInput::at(Pt { x: to.0, y: to.1 }));
    core.pointer_up(&PointerInput::at(Pt { x: to.0, y: to.1 }));
}

fn run(core: &mut EditorCore, id: OperationId, params: &OperationParams) -> bool {
    run_operation(core, id, params, &no_compose)
}

/// Covers: [F-ED-26][FS-14-04] the list has every operation of the design and the notices of the original
#[test]
fn lists_every_operation_with_the_original_notices() {
    // The ids keep the order of the design
    let ids: Vec<&str> = IMAGE_OPERATIONS.iter().map(|o| o.id.key()).collect();
    assert_eq!(
        ids,
        [
            "resize-image",
            "resize-canvas",
            "rotate-cw",
            "rotate-ccw",
            "rotate-180",
            "rotate-custom",
            "flip-h",
            "flip-v",
            "auto-crop",
            "flatten"
        ]
    );
    let angle = OperationParams::Rotate {
        angle: 30.0,
        auto_resize: true,
    };
    assert_eq!(
        operation_notice(OperationId::ResizeImage, &OperationParams::None),
        "Image resized."
    );
    assert_eq!(
        operation_notice(OperationId::RotateCustom, &angle),
        "Image rotated by 30 degrees."
    );
    assert_eq!(
        operation_notice(OperationId::FlipV, &OperationParams::None),
        "Image flipped vertically."
    );
    assert_eq!(
        operation_notice(OperationId::RotateCcw, &OperationParams::None),
        "Image rotated 90 degrees counterclockwise."
    );
}

/// Covers: [F-ED-26][FS-14-04] resize image changes the size and scales the annotations with it; undo restores both
#[test]
fn resize_image_scales_the_annotations_and_undo_restores() {
    let mut core = make();
    drag(&mut core, (10.0, 5.0), (20.0, 10.0));
    let params = OperationParams::ResizeImage {
        width: 80,
        height: 40,
    };
    assert!(run(&mut core, OperationId::ResizeImage, &params));
    assert_eq!(core.canvas_size(), (80, 40));
    let a = &core.annotations()[0];
    assert_eq!(
        (a.start_point, a.end_point),
        (Pt { x: 20.0, y: 10.0 }, Pt { x: 40.0, y: 20.0 })
    );
    // Undo restores the size
    core.undo();
    assert_eq!(core.canvas_size(), (40, 20));
}

/// Covers: [F-ED-26][FS-14-04] resize canvas adds margins; the new area has the background colour
#[test]
fn resize_canvas_adds_margins_in_the_background_colour() {
    // The margins add an area around the picture
    let mut core = make();
    let params = OperationParams::ResizeCanvas {
        top: 5,
        right: 0,
        bottom: 0,
        left: 10,
        background: [0, 255, 0, 255],
    };
    assert!(run(&mut core, OperationId::ResizeCanvas, &params));
    assert_eq!(core.canvas_size(), (50, 25));
    assert_eq!(pixel(&core, 2, 2), [0, 255, 0, 255]);
    assert_eq!(pixel(&core, 12, 7), [255, 0, 0, 255]);
}

/// Covers: [F-ED-26][FS-14-04] rotations and flips move the pixels and swap the size when needed
#[test]
fn rotations_and_flips_move_the_pixels() {
    // Each step checks where the colours went
    let mut core = make();
    let none = OperationParams::None;
    assert!(run(&mut core, OperationId::RotateCw, &none));
    assert_eq!(core.canvas_size(), (20, 40));
    // Red was on the left: after a clockwise turn it is on top
    assert_eq!(pixel(&core, 5, 5), [255, 0, 0, 255]);
    assert_eq!(pixel(&core, 5, 35), [0, 0, 255, 255]);
    run(&mut core, OperationId::RotateCcw, &none);
    assert_eq!(core.canvas_size(), (40, 20));
    run(&mut core, OperationId::FlipH, &none);
    assert_eq!(pixel(&core, 5, 5), [0, 0, 255, 255]);
    assert_eq!(pixel(&core, 35, 5), [255, 0, 0, 255]);
    run(&mut core, OperationId::FlipV, &none);
    run(&mut core, OperationId::Rotate180, &none);
    assert_eq!(pixel(&core, 5, 5), [255, 0, 0, 255]);
}

/// Covers: [F-ED-26][FS-14-04] a custom rotation with auto-resize grows the canvas; auto crop removes a uniform border
#[test]
fn custom_rotation_grows_and_auto_crop_removes_the_border() {
    // A turn grows the canvas; a border is trimmed
    let mut core = make();
    let turn = OperationParams::Rotate {
        angle: 45.0,
        auto_resize: true,
    };
    assert!(run(&mut core, OperationId::RotateCustom, &turn));
    assert!(core.canvas_size().0 > 40);
    let mut bordered = make();
    let margin = OperationParams::ResizeCanvas {
        top: 10,
        right: 10,
        bottom: 10,
        left: 10,
        background: [255, 255, 255, 255],
    };
    run(&mut bordered, OperationId::ResizeCanvas, &margin);
    assert_eq!(bordered.canvas_size(), (60, 40));
    assert!(run(
        &mut bordered,
        OperationId::AutoCrop,
        &OperationParams::AutoCrop { tolerance: 10 }
    ));
    assert_eq!(bordered.canvas_size(), (40, 20));
}

/// Covers: [F-ED-26][FS-14-04] flatten merges the annotations into the picture using the composed pixels
#[test]
fn flatten_uses_the_composed_pixels() {
    let mut core = make();
    drag(&mut core, (2.0, 2.0), (12.0, 12.0));
    assert_eq!(core.annotations().len(), 1);
    // Without composed pixels nothing happens
    assert!(!run(&mut core, OperationId::Flatten, &OperationParams::None));
    let composed = || Some(picture());
    assert!(run_operation(
        &mut core,
        OperationId::Flatten,
        &OperationParams::None,
        &composed
    ));
    assert!(core.annotations().is_empty());
}

/// Covers: [F-ED-26][FS-14-04] the aspect ratio helpers round and never return zero
#[test]
fn aspect_helpers_round_and_never_return_zero() {
    assert_eq!(height_for_width((40, 20), 100), 50);
    assert_eq!(width_for_height((40, 20), 50), 100);
    assert_eq!(height_for_width((1000, 1), 1), 1);
}

/// Covers: [F-ED-26][S-ED-01] operations without parameters run at once and report their notice
#[test]
fn parameterless_operations_run_at_once_with_a_notice() {
    let mut core = make();
    let mut runner = OperationRunner::default();
    let first = runner.start(&mut core, OperationId::RotateCw, &no_compose);
    let second = runner.start(&mut core, OperationId::FlipH, &no_compose);
    assert_eq!(first.as_deref(), Some("Image rotated 90 degrees clockwise."));
    assert_eq!(second.as_deref(), Some("Image flipped horizontally."));
    // No dialog was opened for them
    assert!(runner.dialog().is_none());
}

/// Covers: [F-ED-26][S-ED-01] Resize image keeps the aspect ratio while typing and applies the sizes
#[test]
fn resize_image_dialog_keeps_the_aspect_ratio() {
    let mut core = make();
    let mut runner = OperationRunner::default();
    assert!(
        runner
            .start(&mut core, OperationId::ResizeImage, &no_compose)
            .is_none()
    );
    // The dialog is open after start
    let Some(Draft::ResizeImage(draft)) = runner.dialog_mut() else {
        panic!("the resize dialog is open");
    };
    // It starts from the picture's size
    assert_eq!((draft.width, draft.height), (40, 20));
    draft.set_width(100);
    assert_eq!(draft.height, 50);
    // Unlocking the ratio makes the sizes independent
    draft.keep_ratio = false;
    draft.set_height(10);
    assert_eq!(draft.width, 100);
    let notice = runner.apply(&mut core, &no_compose);
    assert_eq!(notice.as_deref(), Some("Image resized."));
    assert_eq!(core.canvas_size(), (100, 10));
    assert!(runner.dialog().is_none());
}

/// Covers: [F-ED-26][S-ED-01] Resize canvas sends the four sides and the colour; Cancel changes nothing
#[test]
fn resize_canvas_dialog_cancel_changes_nothing() {
    // Cancel drops the draft; reopening starts fresh
    let mut core = make();
    let mut runner = OperationRunner::default();
    runner.start(&mut core, OperationId::ResizeCanvas, &no_compose);
    // The dialog is open after start
    let Some(Draft::ResizeCanvas(draft)) = runner.dialog_mut() else {
        panic!("the canvas dialog is open");
    };
    draft.top = 5;
    draft.left = 10;
    runner.cancel();
    assert_eq!(core.canvas_size(), (40, 20));
    // Reopening starts from zero margins and a transparent colour
    runner.start(&mut core, OperationId::ResizeCanvas, &no_compose);
    // The dialog is open after start
    let Some(Draft::ResizeCanvas(draft)) = runner.dialog_mut() else {
        panic!("the canvas dialog is open");
    };
    draft.bottom = 7;
    assert_eq!(
        runner.apply(&mut core, &no_compose).as_deref(),
        Some("Canvas resized.")
    );
    assert_eq!(core.canvas_size(), (40, 27));
    assert_eq!(pixel(&core, 0, 25)[3], 0);
}

/// Covers: [F-ED-26][S-ED-01] custom rotation and auto crop take their parameters; no change means no notice
#[test]
fn rotation_and_auto_crop_dialogs_take_parameters() {
    let mut core = make();
    let mut runner = OperationRunner::default();
    runner.start(&mut core, OperationId::RotateCustom, &no_compose);
    // The dialog is open after start
    let Some(Draft::Rotate(draft)) = runner.dialog_mut() else {
        panic!("the rotation dialog is open");
    };
    // The defaults of the original dialog
    assert_eq!((draft.angle, draft.auto_resize), (15.0, true));
    draft.angle = 30.0;
    draft.auto_resize = false;
    assert_eq!(
        runner.apply(&mut core, &no_compose).as_deref(),
        Some("Image rotated by 30 degrees.")
    );
    runner.start(&mut core, OperationId::AutoCrop, &no_compose);
    // The dialog is open after start
    let Some(Draft::AutoCrop(draft)) = runner.dialog_mut() else {
        panic!("the auto crop dialog is open");
    };
    assert_eq!(draft.tolerance, 10);
    draft.tolerance = 40;
    // The core reports every successful crop as a change, so the notice follows its answer
    assert_eq!(
        runner.apply(&mut core, &no_compose).as_deref(),
        Some("Image auto-cropped.")
    );
    // A run the core rejects (nothing to flatten) raises no notice
    assert!(
        runner
            .start(&mut core, OperationId::Flatten, &no_compose)
            .is_none()
    );
}

/// Covers: [F-ED-26][S-ED-01] without a picture every operation is disabled
#[test]
fn without_a_picture_every_operation_is_disabled() {
    // The rows follow the picture's presence
    let none = sx_feature_editor::operations::operations_view(false);
    assert!(none.iter().all(|row| !row.enabled));
    let some = sx_feature_editor::operations::operations_view(true);
    assert!(some.iter().all(|row| row.enabled));
    assert_eq!(some.len(), 10);
}
