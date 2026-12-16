//! One kittest per viewer screen state (S-VIEW-01) plus the pure input/geometry rules of the window.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui::{Event, Key, Modifiers, TextureOptions, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use sx_feature_viewer::VIEWER_EN;
use sx_feature_viewer::rules::{IDENTITY_VIEWER_TRANSFORM, ViewerTransform};
use sx_feature_viewer::ui::events::{ViewerInput, viewer_inputs};
use sx_feature_viewer::ui::model::{build_viewer_view, picture_area, picture_rect};
use sx_feature_viewer::ui::render::{Draw, ViewerFrame, show_viewer};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_ui_kit::theme::{Accent, Mode, Theme};

struct Rig {
    index: usize,
    count: usize,
    picture: bool,
    texture: Option<egui::TextureHandle>,
    frame: ViewerFrame,
    previous_clicked: bool,
}

fn viewer(index: usize, count: usize, picture: bool) -> Harness<'static, Rig> {
    // Renders the viewer for a list position, with or without a decoded picture
    // The rig carries the view the closure draws
    let mut h = Harness::builder().with_size(vec2(640.0, 480.0)).build_ui_state(
        |ui, r: &mut Rig| {
            let mut i18n = I18n::new();
            i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
            i18n.add_resource("en", "viewer", VIEWER_EN).unwrap();
            let theme = Theme::new(Mode::Dark, Accent::default_accent());
            theme.apply(ui.ctx());
            sx_ui_kit::icons::install(ui.ctx());
            let image = egui::ColorImage::from_rgba_unmultiplied([40, 20], &[200; 40 * 20 * 4]);
            let texture = r
                .texture
                .get_or_insert_with(|| ui.ctx().load_texture("v", image, TextureOptions::LINEAR));
            let size = r.picture.then_some((40, 20));
            let view = build_viewer_view(r.index, r.count, r.picture.then_some("a.png"), size);
            let tex = r.picture.then_some(&*texture);
            let draw = Draw {
                theme: &theme,
                i18n: &i18n,
                view: &view,
                texture: tex,
                transform: IDENTITY_VIEWER_TRANSFORM,
            };
            r.frame = show_viewer(ui, &draw);
            r.previous_clicked |= r.frame.previous;
        },
        Rig {
            index,
            count,
            picture,
            texture: None,
            frame: ViewerFrame::default(),
            previous_clicked: false,
        },
    );
    h.input_mut().focused = true;
    h.run();
    h
}

fn has(h: &Harness<'_, Rig>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

/// Covers: [S-VIEW-01] first of several: only the next chevron and "1 / 3" show
#[test]
fn first_of_a_list_has_only_next() {
    let h = viewer(0, 3, true);
    assert!(!has(&h, "viewer-prev") && has(&h, "viewer-next") && has(&h, "viewer-status"));
}

/// Covers: [S-VIEW-01] in the middle both chevrons show
#[test]
fn middle_of_a_list_has_both_chevrons() {
    let h = viewer(1, 3, true);
    assert!(has(&h, "viewer-prev") && has(&h, "viewer-next"));
}

/// Covers: [S-VIEW-01] the last picture has no next chevron, and the previous one reports
#[test]
fn last_of_a_list_has_only_previous() {
    // The last picture has only the previous chevron
    let mut h = viewer(2, 3, true);
    assert!(has(&h, "viewer-prev"), "prev");
    assert!(!has(&h, "viewer-next"), "next");
    h.get_by(|n| n.author_id() == Some("viewer-prev")).click();
    h.run();
    assert!(h.state().previous_clicked);
}

/// Covers: [S-VIEW-01] a single picture shows no chevrons
#[test]
fn single_picture_has_no_chevrons() {
    let h = viewer(0, 1, true);
    assert!(!has(&h, "viewer-prev") && !has(&h, "viewer-next"));
}

/// Covers: [S-VIEW-01] an empty viewer shows the hint and no status or chevrons
#[test]
fn empty_viewer_shows_no_chrome() {
    let h = viewer(0, 0, false);
    assert!(!has(&h, "viewer-prev") && !has(&h, "viewer-next") && !has(&h, "viewer-status"));
}

/// Covers: [S-VIEW-01] a picture larger than the stage fits it and zoom scales it around the centre of the picture area
#[test]
fn picture_fits_then_zooms() {
    // A picture twice the stage's size, so the fit is the part that is tested (a small one is never enlarged: UI-F-14-01)
    let stage = egui::Rect::from_min_size(pos2(0.0, 0.0), vec2(720.0, 400.0));
    let area = picture_area(stage);
    let big = vec2(2.0 * area.width(), 2.0 * area.height());
    let fit = picture_rect(stage, big, &IDENTITY_VIEWER_TRANSFORM);
    assert_eq!(fit.size(), area.size());
    let zoomed = picture_rect(
        stage,
        big,
        &ViewerTransform {
            scale: 0.5,
            x: 0.0,
            y: 0.0,
        },
    );
    assert_eq!(zoomed.size(), area.size() * 0.5);
    assert_eq!(zoomed.center(), area.center());
}

/// Covers: [UI-F-14-01] a 320 × 200 picture on a 2560 × 1440 stage is drawn at 320 × 200, never enlarged to the stage, centred in the area
/// inside the layer's padding (`$TS` `.sx-viewer-image { max-width: 100%; max-height: 100% }`, `.sx-viewer-layer { padding: 50px 90px 54px }`)
#[test]
fn a_small_picture_keeps_its_size_and_sits_in_the_middle_of_the_padded_layer() {
    let stage = egui::Rect::from_min_size(pos2(0.0, 0.0), vec2(2560.0, 1440.0));
    let rect = picture_rect(stage, vec2(320.0, 200.0), &IDENTITY_VIEWER_TRANSFORM);
    assert_eq!(rect.size(), vec2(320.0, 200.0));
    // The layer runs from 90 to 2470 across and from 50 to 1386 down: its middle is (1280, 718)
    assert_eq!(rect.center(), pos2(1280.0, 718.0));
    // Zoom is the user's own act: 2x enlarges it
    let zoomed = picture_rect(
        stage,
        vec2(320.0, 200.0),
        &ViewerTransform {
            scale: 2.0,
            x: 0.0,
            y: 0.0,
        },
    );
    assert_eq!(zoomed.size(), vec2(640.0, 400.0));
}

/// Covers: [UI-F-14-02] a 4000 × 3000 picture is fitted down into the padded layer (2380 × 1336 of the 2560 × 1440 stage), keeping its ratio
#[test]
fn a_large_picture_is_fitted_down_into_the_padded_layer() {
    let stage = egui::Rect::from_min_size(pos2(0.0, 0.0), vec2(2560.0, 1440.0));
    let rect = picture_rect(stage, vec2(4000.0, 3000.0), &IDENTITY_VIEWER_TRANSFORM);
    // The height limits: 1336 / 3000 of the picture
    assert!((rect.height() - 1336.0).abs() < 0.01, "height {}", rect.height());
    assert!(
        (rect.width() - 4000.0 * 1336.0 / 3000.0).abs() < 0.01,
        "width {}",
        rect.width()
    );
    // Inside the padded layer, on its middle
    assert!(
        rect.min.x >= 90.0 && rect.max.x <= 2470.0 && rect.min.y >= 50.0 && rect.max.y <= 1386.0,
        "rect {rect:?}"
    );
    assert_eq!(rect.center(), pos2(1280.0, 718.0));
}

fn key(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

fn wheel(dy: f32, modifiers: Modifiers) -> Event {
    Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: vec2(0.0, dy),
        modifiers,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
    }
}

/// Covers: [S-VIEW-01][FS-14-13] arrows step, Esc/Enter/Space close, the wheel steps and Ctrl+wheel zooms
#[test]
fn keys_and_wheel_map_to_inputs() {
    // Keys and wheel turns map to their viewer inputs
    let events = [
        key(Key::ArrowLeft),
        key(Key::ArrowRight),
        key(Key::Escape),
        key(Key::Enter),
        key(Key::Space),
    ];
    assert_eq!(
        viewer_inputs(&events),
        vec![
            ViewerInput::Previous,
            ViewerInput::Next,
            ViewerInput::Close,
            ViewerInput::Close,
            ViewerInput::Close
        ]
    );
    let ctrl = Modifiers {
        command: true,
        ctrl: true,
        ..Modifiers::NONE
    };
    let events = [
        wheel(1.0, Modifiers::NONE),
        wheel(-1.0, Modifiers::NONE),
        wheel(1.0, ctrl),
        wheel(0.0, ctrl),
    ];
    assert_eq!(
        viewer_inputs(&events),
        vec![ViewerInput::Previous, ViewerInput::Next, ViewerInput::Zoom(1.0)]
    );
}
