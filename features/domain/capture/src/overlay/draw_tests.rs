//! Ported from `$TS` `region-crosshair.test.ts` and `region-overlay-live.test.ts`, on recorded operations.

use super::*;
use crate::overlay::state::{OverlayContext, initial_state};
use sx_geometry::Physical;

fn display() -> Rect<Physical> {
    Rect::new(0.0, 0.0, 400.0, 300.0)
}

fn state_for(options: &RegionCaptureOptions, selection: Option<Rect<Physical>>) -> OverlayState {
    let ctx = OverlayContext {
        mode: crate::ports::SelectMode::Rectangle,
        options: options.clone(),
        display_bounds: display(),
        virtual_bounds: display(),
        displays: Vec::new(),
        windows: Vec::new(),
        cursor_warp: true,
        render_scaling: 1.0,
        last_region: None,
    };
    OverlayState {
        pointer: Pt { x: 100.0, y: 50.0 },
        selection,
        ..initial_state(0.0, &ctx)
    }
}

fn scene(options: &RegionCaptureOptions, selection: Option<Rect<Physical>>, live: bool) -> Vec<Op> {
    let state = state_for(options, selection);
    build_scene(&DrawInput {
        live,
        frame_size: None,
        pixels: None,
        origin: Pt { x: 0.0, y: 0.0 },
        size: (400.0, 300.0),
        scale_factor: 1.0,
        state: &state,
        options,
        takes_display: false,
    })
}

/// Every line segment of a scene, in order.
fn segments(options: &RegionCaptureOptions) -> Vec<[f64; 4]> {
    scene(options, None, false)
        .into_iter()
        .flat_map(|op| match op {
            Op::Lines { segments, .. } => segments,
            Op::Frame
            | Op::Fill { .. }
            | Op::Clear { .. }
            | Op::CutOut { .. }
            | Op::Stroke { .. }
            | Op::Text { .. }
            | Op::Magnifier { .. } => Vec::new(),
        })
        .collect()
}

fn crosshair(screen: bool, center: bool) -> RegionCaptureOptions {
    RegionCaptureOptions {
        show_magnifier: false,
        show_info: false,
        show_screen_crosshair: screen,
        show_center_crosshair: center,
        ..RegionCaptureOptions::default()
    }
}

/// Covers: [F-RGN-16] ShowScreenCrosshair draws full-width and full-height lines through the pointer
#[test]
fn screen_crosshair_spans_the_display() {
    assert_eq!(
        segments(&crosshair(true, false)),
        vec![[100.5, 0.0, 100.5, 300.0], [0.0, 50.5, 400.0, 50.5]]
    );
}

/// Covers: [F-RGN-16] ShowCenterCrosshair draws a short 16 px cross at the pointer
#[test]
fn center_crosshair_is_sixteen_pixels() {
    assert_eq!(
        segments(&crosshair(false, true)),
        vec![[92.0, 50.5, 108.0, 50.5], [100.5, 42.0, 100.5, 58.0]]
    );
}

/// Covers: [F-RGN-16] both off draws no crosshair; both on draws both
#[test]
fn crosshair_off_and_on() {
    assert!(segments(&crosshair(false, false)).is_empty());
    assert_eq!(segments(&crosshair(true, true)).len(), 4);
}

fn quiet() -> RegionCaptureOptions {
    RegionCaptureOptions {
        show_info: false,
        show_magnifier: false,
        ..RegionCaptureOptions::default()
    }
}

fn selection() -> Option<Rect<Physical>> {
    Some(Rect::new(10.0, 20.0, 100.0, 50.0))
}

fn images(ops: &[Op]) -> usize {
    ops.iter()
        .filter(|op| matches!(op, Op::Frame | Op::CutOut { .. }))
        .count()
}

fn is_hundredth_fill(op: &Op) -> bool {
    matches!(op, Op::Fill { color, .. } if color.a == 0.01)
}

/// Covers: [F-RGN-01] live mode never draws the frozen frame and keeps the selection at alpha 0.01
#[test]
fn live_mode_keeps_the_selection_barely_visible() {
    let live = scene(&quiet(), selection(), true);
    let frozen = scene(&quiet(), selection(), false);
    // The frozen mode blits the frame (full screen, then the cut-out); live never does
    assert!(images(&frozen) > 0);
    assert_eq!(images(&live), 0);
    // Live cuts the selection out of the dim and refills it with alpha 0.01
    let cut = Op::Clear {
        rect: Rect::new(10.0, 20.0, 100.0, 50.0),
    };
    assert!(live.contains(&cut));
    assert!(live.iter().any(is_hundredth_fill));
}

/// Covers: [F-RGN-01] a dim strength of 0 keeps a 1 % dim in live mode
#[test]
fn live_mode_keeps_one_percent_dim() {
    let options = RegionCaptureOptions {
        background_dim_strength: 0.0,
        ..quiet()
    };
    assert!(scene(&options, None, true).iter().any(is_hundredth_fill));
}

/// Covers: [F-RGN-01] the bright cut-out is one source-rect blit of the part on this display
#[test]
fn cut_out_is_one_blit_clipped_to_the_display() {
    let ops = scene(&quiet(), Some(Rect::new(350.0, 20.0, 100.0, 50.0)), false);
    // Find the one blit op that is the bright cut-out
    let cut = ops.iter().find_map(|op| match op {
        Op::CutOut { src, dst } => Some((*src, *dst)),
        Op::Frame
        | Op::Fill { .. }
        | Op::Clear { .. }
        | Op::Stroke { .. }
        | Op::Lines { .. }
        | Op::Text { .. }
        | Op::Magnifier { .. } => None,
    });
    // Only x 350..400 of the selection is on this 400 px wide display
    assert_eq!(
        cut,
        Some((
            Rect::new(350.0, 20.0, 50.0, 50.0),
            Rect::new(350.0, 20.0, 50.0, 50.0)
        ))
    );
}

/// In the Studio's pick the display is outlined while no window is under the pointer. Covers: [F-RL-REC-08]
#[test]
fn the_display_is_outlined_when_a_click_would_take_it() {
    let options = RegionCaptureOptions::default();
    let mut state = state_for(&options, None);
    let outlines = |state: &OverlayState| {
        build_scene(&DrawInput {
            live: false,
            frame_size: None,
            pixels: None,
            origin: Pt { x: 0.0, y: 0.0 },
            size: (400.0, 300.0),
            scale_factor: 1.0,
            state,
            options: &options,
            takes_display: true,
        })
        .into_iter()
        .filter_map(|op| {
            // Only outlines matter
            if let Op::Stroke { rect, .. } = op {
                Some(rect)
            } else {
                None
            }
        })
        .collect::<Vec<_>>()
    };
    assert_eq!(outlines(&state), [Rect::new(1.0, 1.0, 398.0, 298.0)]);
    // A window under the pointer is the target instead
    let window = Rect::new(20.0, 30.0, 120.0, 80.0);
    state.hover = Some(crate::overlay::state::WindowHit {
        id: "w1".into(),
        bounds: window,
    });
    assert_eq!(outlines(&state), [Rect::new(20.0, 30.0, 120.0, 80.0)]);
}
