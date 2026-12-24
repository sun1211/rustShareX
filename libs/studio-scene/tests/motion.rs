//! The cursor, the click effects, the camera and the webcam in a finished frame (plan v8 U-21, U-23, U-25, U-27 and U-28).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;
use sx_beautify::BackgroundSources;
use sx_cursor_telemetry::{CursorShape, Interaction, Sample};
use sx_raster::RgbaImage;
use sx_studio_model::{
    ClickEffect, Crop, CursorLook, CursorStyle, FrameLook, IdleHide, Moment, Padding, TimeRange, Webcam,
    WebcamFrame, WebcamPosition, WebcamShape, ZoomFocus, ZoomMode, ZoomMotion, ZoomRegion,
};
use sx_studio_motion::{Camera, CameraPath, CursorPath};
use sx_studio_scene::{CursorLayer, Layer, SceneRenderer, Shot, WebcamLayer};
use sx_test_support::images::{Rgba as GoldenRgba, Tolerance};

const SIZE: (u32, u32) = (640, 360);

fn look(padding: f64) -> FrameLook {
    FrameLook {
        aspect_ratio: "16:9".into(),
        padding: Padding::all(padding),
        ..FrameLook::default()
    }
}

/// Fields of 40 pixels in two greys with a red one in the middle.
fn recording() -> RgbaImage {
    let mut data = Vec::new();
    // Row by row
    for y in 0..SIZE.1 {
        for x in 0..SIZE.0 {
            // A chessboard
            let grey = if (x / 40 + y / 40) % 2 == 0 { 150 } else { 205 };
            // One field is red, so a wrong place shows
            data.extend(if (x / 40, y / 40) == (8, 4) {
                [220, 40, 40, 255]
            } else {
                [grey, grey, grey, 255]
            });
        }
    }
    RgbaImage::new(SIZE.0, SIZE.1, data).unwrap()
}

/// A webcam picture: green on the left, blue on the right, a white stripe at the top.
fn face() -> RgbaImage {
    let mut data = Vec::new();
    // Row by row
    for y in 0..120 {
        for x in 0..160 {
            // The stripe first, then the halves
            data.extend(match (y < 20, x < 80) {
                (true, _) => [255, 255, 255, 255],
                (_, true) => [30, 160, 60, 255],
                (_, false) => [40, 70, 200, 255],
            });
        }
    }
    RgbaImage::new(160, 120, data).unwrap()
}

fn at(ms: f64) -> Moment {
    Moment {
        output_ms: ms,
        timeline_ms: ms,
        source_ms: ms,
    }
}

fn draw(look: &FrameLook, shot: &Shot<'_>, layers: &[&dyn Layer]) -> RgbaImage {
    SceneRenderer::new(look, &BackgroundSources::default(), SIZE, SIZE)
        .unwrap()
        .with_motion_blur(&ZoomMotion::default())
        .render(&recording(), shot, layers)
        .unwrap()
}

/// Compares with the accepted picture; the edges of curves may differ by a little between processors.
fn golden(name: &str, actual: &RgbaImage) {
    let actual = GoldenRgba::new(actual.width(), actual.height(), actual.data().to_vec()).unwrap();
    let tolerance = Tolerance {
        max_channel_delta: 2,
        max_differing_ratio: 0.001,
    };
    sx_test_support::assert_golden!(&format!("studio_scene/{name}"), &actual, tolerance);
}

fn cursor(samples: Vec<Sample>, look: &CursorLook) -> CursorLayer {
    let path = CursorPath::new(samples.into(), look, SIZE, &[], 10_000.0);
    CursorLayer::new(path, look, Crop::default())
}

/// A cursor that rests with `shape` in the red field.
fn resting(shape: CursorShape) -> Vec<Sample> {
    vec![Sample {
        cursor_shape: Some(shape),
        ..Sample::new(0.0, 0.53, 0.5, Interaction::Move)
    }]
}

/// A cursor three times its size on this small picture, so its details can be seen.
fn large() -> CursorLook {
    CursorLook {
        cursor_size: 9.0,
        ..CursorLook::default()
    }
}

/// U-U21-5: the arrow, the text beam and the hand at size 3, and all the others. Covers: [F-RL-LK-05]
#[test]
fn every_shape_has_its_picture() {
    let usual = CursorLook::default();
    assert_eq!(usual.cursor_size, 3.0);
    // The three shapes that are seen most, as large as they are by default
    for (name, shape) in [
        ("cursor_arrow", CursorShape::Arrow),
        ("cursor_text", CursorShape::Text),
        ("cursor_pointer", CursorShape::Pointer),
    ] {
        let layer = cursor(resting(shape), &usual);
        golden(name, &draw(&look(0.0), &Shot::default(), &[&layer]));
    }
    // One cursor per shape on one picture
    let all: Vec<CursorLayer> = CursorShape::ALL
        .into_iter()
        .enumerate()
        .map(|(number, shape)| {
            let (column, row) = ((number % 6) as f64, (number / 6) as f64);
            let sample = Sample {
                cursor_shape: Some(shape),
                ..Sample::new(0.0, 0.08 + column * 0.16, 0.25 + row * 0.45, Interaction::Move)
            };
            cursor(vec![sample], &large())
        })
        .collect();
    let layers: Vec<&dyn Layer> = all.iter().map(|layer| layer as &dyn Layer).collect();
    golden("cursor_shapes", &draw(&look(0.0), &Shot::default(), &layers));
}

/// The styles differ, and "always the arrow" draws it for every shape. Covers: [F-RL-LK-05]
#[test]
fn the_style_changes_the_picture() {
    let with = |change: &dyn Fn(&mut CursorLook), shape| {
        let mut style = large();
        change(&mut style);
        draw(&look(0.0), &Shot::default(), &[&cursor(resting(shape), &style)])
    };
    let styled = |style: CursorStyle| with(&|look| look.cursor_style = style, CursorShape::Text);
    let pictures = [
        styled(CursorStyle::Default),
        styled(CursorStyle::Inverted),
        styled(CursorStyle::Dot),
        styled(CursorStyle::BoldOutline),
    ];
    // Every two of them
    for (number, one) in pictures.iter().enumerate() {
        assert!(
            pictures.iter().skip(number + 1).all(|other| one != other),
            "{number}"
        );
    }
    let forced = with(&|look| look.always_use_pointer_cursor = true, CursorShape::Text);
    assert_eq!(forced, with(&|_| (), CursorShape::Arrow));
}

/// U-U21-6: a cursor that is switched off, hidden by the system, idle or cut away leaves no pixel. Covers: [F-RL-LK-05, F-RL-LK-06]
#[test]
fn a_hidden_cursor_leaves_nothing() {
    let nothing = draw(&look(0.0), &Shot::default(), &[]);
    let off = CursorLook {
        show_cursor: false,
        ..large()
    };
    let shown = |samples: Vec<Sample>, style: &CursorLook, ms: f64| {
        let shot = Shot {
            at: at(ms),
            ..Shot::default()
        };
        draw(&look(0.0), &shot, &[&cursor(samples, style)])
    };
    assert_ne!(shown(resting(CursorShape::Arrow), &large(), 0.0), nothing);
    assert_eq!(shown(resting(CursorShape::Arrow), &off, 0.0), nothing);
    let hidden = vec![Sample {
        cursor_visible: Some(false),
        ..Sample::new(0.0, 0.5, 0.5, Interaction::Move)
    }];
    assert_eq!(shown(hidden, &large(), 0.0), nothing);
    // Half faded after 2650 ms, gone after 2800
    assert_ne!(shown(resting(CursorShape::Arrow), &large(), 2650.0), nothing);
    assert_eq!(shown(resting(CursorShape::Arrow), &large(), 2800.0), nothing);
}

/// U-U21-2: a frame after a seek has the bytes of the same frame after playing up to it. Covers: [F-RL-LK-05]
#[test]
fn a_seek_draws_the_same_bytes() {
    let walk: Vec<Sample> = (0..90)
        .map(|n| {
            let t = f64::from(n) / 30.0;
            Sample::new(
                t * 1000.0,
                0.5 + 0.4 * (t * 2.0).sin(),
                0.5 + 0.3 * t.cos(),
                Interaction::Move,
            )
        })
        .collect();
    let frame = |layer: &CursorLayer, number: u32| {
        let shot = Shot {
            at: at(f64::from(number) * 1000.0 / 30.0),
            ..Shot::default()
        };
        draw(&look(0.0), &shot, &[layer])
    };
    let played = cursor(walk.clone(), &CursorLook::default());
    let frames: Vec<RgbaImage> = (0..60).map(|number| frame(&played, number)).collect();
    // From the last to the first
    for number in [59_u32, 31, 8] {
        let sought = cursor(walk.clone(), &CursorLook::default());
        assert!(
            frame(&sought, number) == frames[number as usize],
            "frame {number}"
        );
    }
}

/// A look with a click effect; the cursor itself is hidden by its idle time far away.
fn effect(kind: ClickEffect) -> CursorLook {
    CursorLook {
        cursor_click_effect: kind,
        cursor_click_effect_color: "#2563EB".into(),
        cursor_size: 6.0,
        cursor_idle_hide: IdleHide {
            enabled: false,
            ..IdleHide::default()
        },
        ..CursorLook::default()
    }
}

/// The frame `ms` after a short click.
fn clicked(kind: ClickEffect, ms: f64) -> RgbaImage {
    let click = |time, interaction| Sample {
        mouse_button: Some(1),
        ..Sample::new(time, 0.5, 0.5, interaction)
    };
    let samples = vec![
        Sample::new(0.0, 0.5, 0.5, Interaction::Move),
        click(1000.0, Interaction::Click),
        click(1040.0, Interaction::MouseUp),
    ];
    let shot = Shot {
        at: at(1000.0 + ms),
        ..Shot::default()
    };
    draw(&look(0.0), &shot, &[&cursor(samples, &effect(kind))])
}

/// U-U23-2: each effect at its start, in its middle and at its end. Ripple and burst last half of the 600 ms.
/// Covers: [F-RL-LK-07]
#[test]
fn every_click_effect_has_its_pictures() {
    // The effects with the length they have by default
    for (name, kind, length) in [
        ("spotlight", ClickEffect::Spotlight, 600.0),
        ("ripple", ClickEffect::Ripple, 300.0),
        ("echo", ClickEffect::Echo, 600.0),
        ("burst", ClickEffect::Burst, 300.0),
    ] {
        golden(&format!("click_{name}_0"), &clicked(kind, 0.0));
        golden(&format!("click_{name}_50"), &clicked(kind, length / 2.0));
        golden(&format!("click_{name}_100"), &clicked(kind, length));
        // Nothing is left of it at the end
        assert_eq!(
            clicked(kind, length),
            clicked(ClickEffect::None, length),
            "{name}"
        );
    }
}

/// U-U23-3: without an effect a click adds nothing but the cursor, whose bounce is over after 230 ms. Covers: [F-RL-LK-07]
#[test]
fn no_effect_draws_nothing() {
    assert_eq!(
        clicked(ClickEffect::None, 250.0),
        clicked(ClickEffect::None, 2000.0)
    );
    assert_ne!(
        clicked(ClickEffect::Ripple, 100.0),
        clicked(ClickEffect::None, 100.0)
    );
}

/// The camera at `ms` of a zoom of depth 3 on the red field, from 1 s to 8 s.
fn zoomed(look: &FrameLook, ms: f64) -> Camera {
    let zooms = [ZoomRegion {
        id: "zoom-1".into(),
        start_ms: 1000,
        end_ms: 8000,
        mode: Some(ZoomMode::Manual),
        focus: ZoomFocus { cx: 0.53, cy: 0.5 },
        ..ZoomRegion::default()
    }];
    let place = sx_studio_scene::SceneLayout::new(look, SIZE, SIZE).place();
    let motion = ZoomMotion::default();
    CameraPath::new(&zooms, &motion, Arc::from([]), &[], Crop::default(), place).at(ms)
}

/// U-U27-3 and the pixels of U-25: a frame on the way into a zoom is blurred, one inside of it is sharp and 1.8 times as large; the
/// cursor goes with the recording. Covers: [F-RL-LK-08, F-RL-LK-16]
#[test]
fn a_zoom_enlarges_the_recording() {
    let look = look(30.0);
    // On the way, and there
    for (name, ms) in [("zoom_on_the_way", 1150.0), ("zoom_there", 5000.0)] {
        let shot = Shot {
            at: at(ms),
            camera: zoomed(&look, ms),
            ..Shot::default()
        };
        let style = CursorLook {
            cursor_idle_hide: IdleHide {
                enabled: false,
                ..IdleHide::default()
            },
            ..CursorLook::default()
        };
        let layer = cursor(resting(CursorShape::Arrow), &style);
        golden(name, &draw(&look, &shot, &[&layer]));
    }
}

/// U-U27-1: a camera at rest does not blur, also inside a zoom; a moving one does. Covers: [F-RL-LK-16]
#[test]
fn a_camera_at_rest_is_sharp() {
    let look = look(0.0);
    let still = ZoomMotion {
        zoom_motion_blur: 0.0,
        ..ZoomMotion::default()
    };
    // Compared with a picture that has no blur at all
    let same = |ms: f64| {
        let shot = Shot {
            at: at(ms),
            camera: zoomed(&look, ms),
            ..Shot::default()
        };
        let sharp = SceneRenderer::new(&look, &BackgroundSources::default(), SIZE, SIZE)
            .unwrap()
            .with_motion_blur(&still)
            .render(&recording(), &shot, &[])
            .unwrap();
        sharp == draw(&look, &shot, &[])
    };
    assert!(same(500.0), "before the zoom");
    assert!(same(5000.0), "inside the zoom");
    assert!(!same(1250.0), "on the way");
}

/// The webcam of the tests, without shadow and with a sharp edge.
fn bubble(change: impl Fn(&mut Webcam)) -> Webcam {
    let mut webcam = Webcam {
        enabled: true,
        ..Webcam::default()
    };
    change(&mut webcam);
    webcam
}

fn with_webcam(webcam: &Webcam, camera: Camera, ms: f64) -> RgbaImage {
    let face = face();
    let shot = Shot {
        at: at(ms),
        camera,
        webcam: Some(&face),
        backdrop: None,
    };
    draw(&look(0.0), &shot, &[&WebcamLayer::new(webcam)])
}

/// U-U28-2: circle, squircle, an own place and the picture without the mirror. Covers: [F-RL-LK-11]
#[test]
fn the_bubble_has_its_shapes_and_places() {
    // One webcam per picture
    let circle = bubble(|_| ());
    let squircle = bubble(|webcam| {
        webcam.shape = WebcamShape::Squircle;
        webcam.roundness = 60.0;
        webcam.position_preset = WebcamPosition::TopLeft;
        webcam.preview_frame = WebcamFrame::Standard;
    });
    let own = bubble(|webcam| {
        webcam.shape = WebcamShape::Rectangle;
        webcam.position_preset = WebcamPosition::Custom;
        (webcam.position_x, webcam.position_y) = (0.3, 0.7);
        (webcam.width, webcam.height) = (60.0, 30.0);
        webcam.preview_frame = WebcamFrame::Standard;
        webcam.shadow = 0.6;
    });
    let plain = bubble(|webcam| webcam.mirror = false);
    // Four pictures
    for (name, webcam) in [
        ("webcam_circle", &circle),
        ("webcam_squircle", &squircle),
        ("webcam_own_place", &own),
        ("webcam_not_mirrored", &plain),
    ] {
        golden(name, &with_webcam(webcam, Camera::default(), 0.0));
    }
}

/// U-U28-4: outside of its visible ranges, switched off or without a picture there is no bubble. Covers: [F-RL-LK-11]
#[test]
fn the_bubble_keeps_to_its_ranges() {
    // Shown for one second only
    let ranged = bubble(|webcam| {
        webcam.visible_ranges = Some(vec![TimeRange {
            start_ms: 1000,
            end_ms: 2000,
        }]);
    });
    let nothing = draw(&look(0.0), &Shot::default(), &[]);
    let shown = |ms: f64| with_webcam(&ranged, Camera::default(), ms) != nothing;
    assert_eq!(
        [shown(999.0), shown(1000.0), shown(1999.0), shown(2000.0)],
        [false, true, true, false]
    );
    assert_eq!(with_webcam(&Webcam::default(), Camera::default(), 0.0), nothing);
    let empty = draw(&look(0.0), &Shot::default(), &[&WebcamLayer::new(&ranged)]);
    assert_eq!(empty, nothing);
}

/// U-U28-5: the bubble gives way to a zoom only when it is told to. Covers: [F-RL-LK-11]
#[test]
fn the_bubble_reacts_to_a_zoom_when_it_should() {
    let layout = sx_studio_scene::SceneLayout::new(&look(0.0), SIZE, SIZE);
    let width = |react: bool, zoom: f64| {
        let webcam = bubble(|webcam| webcam.react_to_zoom = react);
        WebcamLayer::new(&webcam).place(&layout, zoom).width
    };
    // Half of the shorter side
    assert_eq!(
        [width(true, 1.0), width(false, 1.0), width(false, 2.0)],
        [180.0; 3]
    );
    // 1 - (1 - 1/2) x 0.7
    assert!((width(true, 2.0) - 180.0 * 0.65).abs() < 1e-9);
}
