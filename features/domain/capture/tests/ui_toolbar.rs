//! The capture toolbar of the region overlay lays out as the old one (`$TS annotation-toolbar.tsx`: a flex bar that wraps,
//! rows centred, never wider than the display less 16 points).
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui::{FontFamily, Pos2, Rect, Shape, Vec2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use sx_feature_capture::overlay::annotate::ToolbarPosition;
use sx_feature_capture::overlay::draw::{Color, Op};
use sx_feature_capture::ui::magnifier::MagnifierTexture;
use sx_feature_capture::ui::paint::{Surface, render_ops};
use sx_feature_capture::ui::toolbar::{ToolbarView, render_toolbar};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// The first row of the old bar on a small display: the region button and the first nine tools.
const FIRST: [&str; 10] = [
    "region-tool-region",
    "region-tool-rectangle",
    "region-tool-ellipse",
    "region-tool-arrow",
    "region-tool-line",
    "region-tool-freehand",
    "region-tool-text",
    "region-tool-step",
    "region-tool-blur",
    "region-tool-pixelate",
];

/// The second row: the last tool, then undo and the two end buttons.
const SECOND: [&str; 4] = [
    "region-tool-highlight",
    "region-undo",
    "region-confirm",
    "region-cancel",
];

/// The bar of a display `size` points big, and the rectangle it took.
fn draw(size: Vec2) -> (Harness<'static, Rect>, Rect) {
    let view = ToolbarView {
        tools: true,
        active: None,
        can_undo: false,
        position: ToolbarPosition {
            left: 0.0,
            top: None,
            bottom: Some(12.0),
        },
        height: size.y,
        width: size.x,
        pass_through: false,
    };
    // The state of the frame is the rectangle the bar took; the app's theme sets the row heights, the icons need their loader
    let theme = Theme::new(Mode::Dark, Accent::default_accent());
    let mut h = Harness::builder().with_size(size).build_ui_state(
        move |ui, rect: &mut Rect| {
            theme.apply(ui.ctx());
            sx_ui_kit::icons::install(ui.ctx());
            sx_ui_kit::fonts::install(ui.ctx());
            *rect = render_toolbar(ui, &view).1;
        },
        Rect::NOTHING,
    );
    h.run();
    let bar = *h.state();
    (h, bar)
}

/// The rectangle of the button with the author id `id`.
fn at(h: &Harness<'static, Rect>, id: &str) -> Rect {
    h.get_by(|n| n.author_id() == Some(id)).rect()
}

/// Covers: [UI-S-07-04]
#[test]
fn a_small_display_wraps_the_bar_at_its_width_and_centres_both_rows() {
    let (h, bar) = draw(vec2(400.0, 300.0));
    // The display less 16 points, as `max-width: calc(100% - 16px)`
    assert!((bar.width() - 384.0).abs() < 0.5, "bar {bar:?}");
    // Two rows of 32, 4 between them and 4 of padding above and below, 12 above the display's bottom edge
    assert!((bar.height() - 76.0).abs() < 0.5, "bar {bar:?}");
    assert!((bar.max.y - 288.0).abs() < 0.5, "bar {bar:?}");
    // Each row holds the old buttons in the old order, left to right
    for row in [&FIRST[..], &SECOND[..]] {
        let rects: Vec<Rect> = row.iter().map(|id| at(&h, id)).collect();
        // Neighbours share the row and grow to the right
        for pair in rects.windows(2) {
            assert!((pair[0].min.y - pair[1].min.y).abs() < 0.5, "{row:?}: {pair:?}");
            assert!(pair[0].max.x < pair[1].min.x, "{row:?}: {pair:?}");
        }
        // Centred: as much room left of the first as right of the last
        let (first, last) = (rects[0], rects[rects.len() - 1]);
        let (before, after) = (first.min.x - bar.min.x, bar.max.x - last.max.x);
        assert!((before - after).abs() < 1.0, "{row:?}: {before} and {after}");
    }
    assert!(at(&h, SECOND[0]).min.y > at(&h, FIRST[0]).max.y, "two rows");
}

/// Covers: [UI-S-07-04]
#[test]
fn a_large_display_keeps_every_button_on_one_row() {
    let (h, bar) = draw(vec2(1440.0, 900.0));
    let top = at(&h, FIRST[0]).min.y;
    // Nothing wraps when there is room
    for id in FIRST.iter().chain(SECOND.iter()) {
        assert!((at(&h, id).min.y - top).abs() < 0.5, "{id} wrapped");
    }
    // 14 buttons of 32, two separators of 5, 15 gaps of 4 and 4 of padding on both sides
    assert!((bar.width() - 526.0).abs() < 0.5, "bar {bar:?}");
}

/// Covers: [UI-S-07-04] the pointer text stands on the point it is given, in the monospace face, as the old canvas
/// `fillText` with `HUD_FAMILY` draws it
#[test]
fn the_overlay_text_stands_on_its_baseline_in_the_monospace_face() {
    let white = Color {
        r: 255,
        g: 255,
        b: 255,
        a: 1.0,
    };
    let op = Op::Text {
        text: "X: 1".to_owned(),
        x: 10.0,
        y: 50.0,
        size: 11.0,
        color: white,
    };
    // One frame that paints only that text
    let mut h = Harness::builder().with_size(vec2(200.0, 100.0)).build_ui_state(
        move |ui, magnifier: &mut MagnifierTexture| {
            let surface = Surface {
                painter: ui.painter(),
                origin: Pos2::ZERO,
                scale: 1.0,
                frame: None,
            };
            render_ops(&surface, magnifier, std::slice::from_ref(&op));
        },
        MagnifierTexture::default(),
    );
    h.run();
    let text = h
        .output()
        .shapes
        .iter()
        .find_map(|c| {
            // Only the text shape says where the words stand
            let Shape::Text(t) = &c.shape else {
                return None;
            };
            Some(t)
        })
        .expect("the text is painted");
    let row = &text.galley.rows[0];
    let baseline = text.pos.y + row.pos.y + row.glyphs[0].pos.y;
    assert!((baseline - 50.0).abs() < 0.5, "baseline {baseline}");
    let family = &text.galley.job.sections[0].format.font_id.family;
    assert_eq!(*family, FontFamily::Monospace);
}
