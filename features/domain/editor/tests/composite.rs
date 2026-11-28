//! The canvas composite (picture + annotations) and the live panel throttle. Ported from `$TS editor-canvas.test.tsx`
//! ("renders through the renderer", "[F-ED-12] ... only the changed region", "a drag renders the canvas on every move").
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::float_cmp)]

use sx_annotations::{RenderContext, pt, render_annotations};
use sx_editor_core::{EditorCore, EditorTool, ImageEditorOptions, PointerInput};
use sx_feature_editor::canvas::{LIVE_PANEL_DELAY_MS, PanelThrottle};
use sx_feature_editor::composite::{Composite, SyncOutcome};
use sx_raster::RgbaImage;

/// A white picture of the given size.
fn picture(width: u32, height: u32) -> RgbaImage {
    RgbaImage::new(width, height, vec![255; (width * height * 4) as usize]).unwrap()
}

/// A core over a white 400x300 picture.
fn core() -> EditorCore {
    let mut core = EditorCore::new(ImageEditorOptions::default());
    core.load_image(picture(400, 300));
    core
}

/// Covers: [F-ED-12][S-ED-01] after the first full render, drawing repaints only the changed region
#[test]
fn after_the_first_full_render_drawing_repaints_only_the_changed_region() {
    let mut core = core();
    let context = RenderContext::default();
    let mut composite = Composite::default();
    // 1. The first pass renders everything once.
    assert_eq!(composite.sync(&core, &context), SyncOutcome::Full);
    // 2. A rectangle being drawn re-renders a small region around it, never the whole picture.
    core.set_active_tool(EditorTool::Rectangle);
    core.pointer_down(&PointerInput::at(pt(50.0, 50.0)));
    core.pointer_move(&PointerInput::at(pt(120.0, 90.0)));
    // A drawn region must have been reported
    let SyncOutcome::Region(region) = composite.sync(&core, &context) else {
        panic!("a drag renders a region");
    };
    assert!(region.x <= 50 && region.y <= 50);
    assert!(region.x + region.width >= 120 && region.y + region.height >= 90);
    assert!(region.width * region.height < 400 * 300 / 4);
    // 3. The patched composite equals a full render of the same list (the region render changes no pixel outside it).
    let expected = render_annotations(&context, core.source_image().unwrap(), &core.render_list()).unwrap();
    assert_eq!(composite.pixels().unwrap(), expected.data());
    // 4. Nothing changed since: the screen is only repainted.
    assert_eq!(composite.sync(&core, &context), SyncOutcome::Repaint);
}

/// Covers: [F-ED-01][S-ED-01] a new picture is rendered in full again and no picture clears the canvas
#[test]
fn a_new_picture_is_rendered_in_full_and_no_picture_clears_the_canvas() {
    let mut core = core();
    let context = RenderContext::default();
    let mut composite = Composite::default();
    composite.sync(&core, &context);
    // 1. The host resets the composite when it loads another picture.
    core.load_image(picture(200, 100));
    composite.reset();
    assert_eq!(composite.sync(&core, &context), SyncOutcome::Full);
    assert_eq!(composite.size(), Some((200, 100)));
    // 2. An editor without a picture shows nothing.
    let empty = EditorCore::new(ImageEditorOptions::default());
    assert_eq!(composite.sync(&empty, &context), SyncOutcome::Cleared);
    assert_eq!(composite.size(), None);
}

/// Covers: [F-ED-12][S-ED-01] a drag renders the canvas on every move but updates the panels at most once per delay
#[test]
fn the_panels_follow_a_drag_at_most_once_per_delay_and_at_once_on_release() {
    let mut throttle = PanelThrottle::default();
    // 1. The first change of a drag updates at once; the next ones inside the delay wait.
    assert!(throttle.should_update(0.0, false));
    let updates = (1..=10)
        .filter(|i| throttle.should_update(f64::from(*i) * 5.0, false))
        .count();
    assert_eq!(updates, 0);
    // 2. After the delay the trailing update comes through.
    assert!(throttle.should_update(LIVE_PANEL_DELAY_MS + 1.0, false));
    // 3. Releasing the pointer updates immediately.
    assert!(throttle.should_update(LIVE_PANEL_DELAY_MS + 2.0, true));
}

/// Covers: [F-ED-12][S-ED-01] the patch uploaded for a region is exactly that part of the picture
#[test]
fn a_region_patch_is_that_part_of_the_picture() {
    let mut core = core();
    let mut composite = Composite::default();
    composite.sync(&core, &RenderContext::default());
    let rect = sx_annotations::PixelRect {
        x: 2,
        y: 1,
        width: 3,
        height: 2,
    };
    let patch = composite.region_rgba(rect).unwrap();
    // 3x2 pixels of 4 bytes, all white like the picture
    assert_eq!(patch.len(), 3 * 2 * 4);
    assert!(patch.iter().all(|b| *b == 255));
    // Outside the picture there is nothing to copy
    assert!(
        composite
            .region_rgba(sx_annotations::PixelRect {
                x: 399,
                y: 0,
                width: 5,
                height: 1
            })
            .is_none()
    );
    core.load_image(picture(10, 10));
}
