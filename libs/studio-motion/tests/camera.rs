//! The camera over a timeline with zooms (plan v8 U-25 and U-26).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;
use sx_cursor_telemetry::{Interaction, Sample};
use sx_studio_model::{
    Crop, Easing, Editor, FocusSpace, ZoomFocus, ZoomMode, ZoomMotion, ZoomRegion, suggest_zooms,
};
use sx_studio_motion::{
    Camera, CameraPath, MAX_PROFILES, Place, Profile, Profiles, recentered, viewport_focus,
};

const FULL: Place = Place {
    x: 0.0,
    y: 0.0,
    width: 1.0,
    height: 1.0,
};
const EASINGS: [Easing; 5] = [
    Easing::Recordly,
    Easing::Glide,
    Easing::Smooth,
    Easing::Snappy,
    Easing::Linear,
];

fn focus(cx: f64, cy: f64) -> ZoomFocus {
    ZoomFocus { cx, cy }
}

fn zoom(start_ms: i64, end_ms: i64, mode: ZoomMode, place: ZoomFocus) -> ZoomRegion {
    ZoomRegion {
        id: format!("zoom-{start_ms}"),
        start_ms,
        end_ms,
        focus: place,
        mode: Some(mode),
        focus_space: Some(FocusSpace::Viewport),
        ..ZoomRegion::default()
    }
}

fn path(zooms: &[ZoomRegion], samples: Vec<Sample>, connect: bool) -> CameraPath {
    let motion = ZoomMotion {
        connect_zooms: connect,
        ..ZoomMotion::default()
    };
    CameraPath::new(zooms, &motion, Arc::from(samples), &[], Crop::default(), FULL)
}

/// The part of the canvas in the picture: left, top, right, bottom.
fn view(camera: Camera) -> [f64; 4] {
    let left = -camera.x / camera.scale;
    let top = -camera.y / camera.scale;
    [left, top, left + 1.0 / camera.scale, top + 1.0 / camera.scale]
}

/// The zoom suggested for one click is nearly complete (1.8) when the click comes, and gone again a while later. Covers: [F-RL-TL-04]
#[test]
fn a_suggested_zoom_is_there_at_the_click() {
    let click = Sample::new(5000.0, 0.5, 0.5, Interaction::Click);
    let mut editor = Editor::default();
    // Suggested and added as the editor does it
    let (_, found) = suggest_zooms(&[click], &[], &[], &editor.zoom_motion, 10_000);
    editor.add_suggested_zooms(&found);
    let path = path(&editor.zooms, Vec::new(), true);
    let scale = |time: f64| path.at(time).scale;
    assert!(scale(5000.0) > 1.7, "{}", scale(5000.0));
    assert!(scale(3000.0) < 1.01 && scale(7000.0) < 1.01);
}

/// U-U25-1: every curve rises from 0 to 1 and never falls. Covers: [F-RL-LK-08]
#[test]
fn a_profile_rises_to_one() {
    // All five curves
    for easing in EASINGS {
        let profile = Profile::new(easing, 1522.575);
        let length = profile.duration_ms();
        assert!(
            (1522.575..1522.575 + 3000.0).contains(&length),
            "{easing:?} {length}"
        );
        let values: Vec<f64> = (0..=1000)
            .map(|n| profile.at(length * f64::from(n) / 1000.0))
            .collect();
        assert_eq!((values[0], values[1000]), (0.0, 1.0), "{easing:?}");
        assert!(values.windows(2).all(|pair| pair[0] <= pair[1]), "{easing:?}");
    }
}

/// U-U25-2: 32 profiles are kept, and a known one is not made again. Covers: [F-RL-LK-08]
#[test]
fn the_profiles_are_kept_up_to_a_limit() {
    let profiles = Profiles::new();
    // More than there is room for
    for number in 0..40_u32 {
        profiles.get(Easing::Linear, 100.0 + f64::from(number));
    }
    assert_eq!((profiles.len(), MAX_PROFILES), (32, 32));
    let last = profiles.get(Easing::Linear, 139.0);
    assert!(Arc::ptr_eq(&last, &profiles.get(Easing::Linear, 139.0)));
}

/// U-U25-3: in the middle a zoom of depth 3 has its scale of 1.8; before and after it the camera shows everything.
/// Covers: [F-RL-TL-03]
#[test]
fn a_zoom_reaches_its_scale() {
    let path = path(
        &[zoom(1000, 9000, ZoomMode::Manual, focus(0.5, 0.5))],
        Vec::new(),
        true,
    );
    // One long zoom at the usual depth
    let scale = |ms: f64| path.at(ms).scale;
    assert!((scale(5000.0) - 1.8).abs() < 1e-6, "{}", scale(5000.0));
    assert_eq!(
        [scale(1000.0), scale(9000.0), scale(500.0), scale(9500.0)],
        [1.0; 4]
    );
    assert!(1.0 < scale(1300.0) && scale(1300.0) < 1.8);
}

/// U-U25-4: between two zooms one second apart the camera stays near when they are connected, and leaves when not.
/// Covers: [F-RL-LK-08]
#[test]
fn close_zooms_are_connected() {
    let zooms = [
        zoom(1000, 6000, ZoomMode::Manual, focus(0.3, 0.3)),
        zoom(7000, 12_000, ZoomMode::Manual, focus(0.7, 0.7)),
    ];
    let least = |connect: bool, zooms: &[ZoomRegion]| {
        let path = path(zooms, Vec::new(), connect);
        (5500..7500)
            .map(|ms| path.at(f64::from(ms)).scale)
            .fold(f64::INFINITY, f64::min)
    };
    assert!(least(true, &zooms) > 1.79, "{}", least(true, &zooms));
    assert_eq!(least(false, &zooms), 1.0);
    // Two seconds are more than the longest gap
    let far = [
        zooms[0].clone(),
        zoom(8000, 12_000, ZoomMode::Manual, focus(0.7, 0.7)),
    ];
    assert_eq!(least(true, &far), 1.0);
    // The second one shows its own place
    let [left, top, ..] = view(path(&zooms, Vec::new(), true).at(9500.0));
    let expected = 0.7 - 0.5 / 1.8;
    assert!(
        (left - expected).abs() < 0.001 && (top - expected).abs() < 0.001,
        "{left} {top}"
    );
}

/// A cursor that walks through the picture for twenty seconds.
fn walk() -> Vec<Sample> {
    (0..=600)
        .map(|n| {
            let t = f64::from(n) / 30.0;
            let (x, y) = (0.5 + 0.5 * (t * 0.9).sin(), 0.5 + 0.5 * (t * 0.7).cos());
            Sample::new(t * 1000.0, x, y, Interaction::Move)
        })
        .collect()
}

/// U-U25-5: a moment looks the same whether 24 or 60 frames a second were asked for before. Covers: [F-RL-LK-08]
#[test]
fn the_frame_rate_does_not_matter() {
    let zooms = [
        zoom(1000, 6000, ZoomMode::Auto, focus(0.3, 0.3)),
        zoom(7000, 12_000, ZoomMode::Auto, focus(0.7, 0.7)),
    ];
    let whole = |fps: u32| {
        let path = path(&zooms, walk(), true);
        // Every half second is a frame of both rates
        (0..fps * 13)
            .map(|frame| (frame, path.at(f64::from(frame) * 1000.0 / f64::from(fps))))
            .filter(|(frame, _)| frame % (fps / 2) == 0)
            .map(|(_, camera)| camera)
            .collect::<Vec<_>>()
    };
    let (slow, fast) = (whole(24), whole(60));
    assert_eq!(slow, fast);
    assert_eq!(slow.len(), 26);
    assert!(slow.iter().any(|camera| camera.pan != (0.0, 0.0)));
}

/// U-U26-1: at 60 % of the view the cursor leaves the camera alone, at 80 % it comes to the middle. Covers: [F-RL-LK-09]
#[test]
fn the_camera_moves_when_the_cursor_nears_the_edge() {
    // The view of a double size around the middle goes from 0.25 to 0.75
    let (middle, scale) = (focus(0.5, 0.5), 2.0);
    let in_view = |share: f64| 0.25 + share * 0.5;
    assert_eq!(recentered(middle, focus(in_view(0.6), 0.5), scale), middle);
    assert_eq!(
        recentered(middle, focus(in_view(0.8), 0.5), scale),
        focus(in_view(0.8), 0.5)
    );
    // Each direction on its own
    assert_eq!(
        recentered(middle, focus(0.5, in_view(0.1)), scale),
        focus(0.5, in_view(0.1))
    );
}

/// U-U26-2: a following zoom goes until the cursor is in the inner half of its view, a manual one stays. Covers: [F-RL-LK-09]
#[test]
fn only_an_automatic_zoom_follows() {
    // The cursor goes from one corner towards the other
    let samples = vec![
        Sample::new(0.0, 0.3, 0.3, Interaction::Move),
        Sample::new(4000.0, 0.3, 0.3, Interaction::Move),
        Sample::new(4500.0, 0.7, 0.65, Interaction::Move),
        Sample::new(20_000.0, 0.7, 0.65, Interaction::Move),
    ];
    let middle = |mode: ZoomMode, ms: f64| {
        let path = path(&[zoom(0, 12_000, mode, focus(0.3, 0.3))], samples.clone(), true);
        let [left, top, right, bottom] = view(path.at(ms));
        [(left + right) / 2.0, (top + bottom) / 2.0]
    };
    let near = |a: [f64; 2], b: [f64; 2]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.002);
    assert!(near(middle(ZoomMode::Manual, 3500.0), [0.3, 0.3]));
    assert!(near(middle(ZoomMode::Manual, 7000.0), [0.3, 0.3]));
    assert!(near(middle(ZoomMode::Auto, 3500.0), [0.3, 0.3]));
    // It stops as soon as the cursor is a quarter of the view (1 / 1.8) from the middle or nearer
    let [x, y] = middle(ZoomMode::Auto, 7000.0);
    let reach = 0.25 / 1.8 + 1e-6;
    assert!((0.7 - x).abs() <= reach && (0.65 - y).abs() <= reach, "{x} {y}");
    assert!(x > 0.5 && y > 0.5, "{x} {y}");
}

/// U-U26-3: a place in the recording is another one in its visible part. Covers: [F-RL-LK-09]
#[test]
fn a_focus_goes_through_the_crop() {
    let crop = Crop {
        x: 0.25,
        y: 0.25,
        width: 0.5,
        height: 0.5,
    };
    assert_eq!(viewport_focus(focus(0.5, 0.375), &crop), focus(0.5, 0.25));
    assert_eq!(viewport_focus(focus(0.25, 0.75), &crop), focus(0.0, 1.0));
    let middle = |space: FocusSpace| {
        let zooms = [ZoomRegion {
            focus_space: Some(space),
            ..zoom(0, 10_000, ZoomMode::Manual, focus(0.4, 0.6))
        }];
        let motion = ZoomMotion::default();
        let path = CameraPath::new(&zooms, &motion, Arc::from([]), &[], crop, FULL);
        let [left, top, right, bottom] = view(path.at(5000.0));
        [(left + right) / 2.0, (top + bottom) / 2.0]
    };
    let near = |a: [f64; 2], b: [f64; 2]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6);
    // Measured in the recording: (0.4 - 0.25) / 0.5 and (0.6 - 0.25) / 0.5
    assert!(
        near(middle(FocusSpace::Source), [0.3, 0.7]),
        "{:?}",
        middle(FocusSpace::Source)
    );
    assert!(near(middle(FocusSpace::Viewport), [0.4, 0.6]));
}

/// U-U26-4: the picture never shows anything beside the recording, also at its corners and on the way. Covers: [F-RL-LK-09]
#[test]
fn the_view_stays_inside_the_recording() {
    let zooms = [
        zoom(500, 5000, ZoomMode::Auto, focus(0.0, 1.0)),
        zoom(6000, 11_000, ZoomMode::Manual, focus(1.0, 0.0)),
        zoom(14_000, 15_000, ZoomMode::Auto, focus(1.0, 1.0)),
    ];
    let path = path(&zooms, walk(), true);
    // Two hundred moments a second
    for frame in 0..3200 {
        let [left, top, right, bottom] = view(path.at(f64::from(frame) * 5.0));
        assert!(left >= -1e-9 && top >= -1e-9, "{frame}: {left} {top}");
        assert!(
            right <= 1.0 + 1e-9 && bottom <= 1.0 + 1e-9,
            "{frame}: {right} {bottom}"
        );
    }
}
