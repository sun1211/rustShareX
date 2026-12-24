//! The drawn cursor over a recording: smoothing, lean, bounce, hiding and the way back (plan v8 U-21, U-22, U-24).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use sx_cursor_telemetry::{CursorShape, Interaction, Sample};
use sx_studio_model::{Clip, CursorLook, IdleHide, Moment};
use sx_studio_motion::{CursorPath, CursorPose, IdleTimes, way_back};

const SIZE: (u32, u32) = (1920, 1080);

fn moved(time_ms: f64, cx: f64, cy: f64) -> Sample {
    Sample::new(time_ms, cx, cy, Interaction::Move)
}

/// A walk over the picture for ten seconds: 30 samples a second, never at rest.
fn walk() -> Vec<Sample> {
    (0..=300)
        .map(|n| {
            let t = f64::from(n) / 30.0;
            moved(
                t * 1000.0,
                0.5 + 0.4 * (t * 1.7).sin(),
                0.5 + 0.4 * (t * 2.3).cos(),
            )
        })
        .collect()
}

/// The moment of the recording itself.
fn at(ms: f64) -> Moment {
    Moment {
        output_ms: ms,
        timeline_ms: ms,
        source_ms: ms,
    }
}

fn path(samples: Vec<Sample>, look: &CursorLook) -> CursorPath {
    CursorPath::new(samples.into(), look, SIZE, &[], 10_000.0)
}

/// U-U21-2 (the motion part): a seek gives exactly what playing up to there gives. Covers: [F-RL-LK-05]
#[test]
fn a_seek_shows_what_playing_shows() {
    let look = CursorLook::default();
    let played = path(walk(), &look);
    let poses: Vec<Option<CursorPose>> = (0..600)
        .map(|frame| played.at(&at(f64::from(frame) * 1000.0 / 60.0)))
        .collect();
    // Backwards, each on a path of its own
    for frame in [599_u32, 431, 77, 3, 0] {
        let sought = path(walk(), &look).at(&at(f64::from(frame) * 1000.0 / 60.0));
        assert_eq!(sought, poses[frame as usize], "frame {frame}");
        assert!(sought.is_some());
    }
}

/// More smoothing trails further behind the recorded cursor. Covers: [F-RL-LK-05]
#[test]
fn the_smoothing_setting_smooths() {
    // A jump across the screen, looked at shortly afterwards
    let jump = vec![
        moved(0.0, 0.2, 0.5),
        moved(1000.0, 0.2, 0.5),
        moved(1033.0, 0.8, 0.5),
    ];
    let place = |smoothing: f64| {
        let look = CursorLook {
            cursor_smoothing: smoothing,
            ..CursorLook::default()
        };
        path(jump.clone(), &look).at(&at(1100.0)).unwrap().x
    };
    let (none, usual, most) = (place(0.0), place(0.67), place(2.0));
    assert!(
        0.2 < most && most < usual && usual < none && none < 0.8,
        "{most} {usual} {none}"
    );
}

/// U-U21-3: the cursor leans to the side it goes to and never more than a eighteenth of pi. Covers: [F-RL-LK-05]
#[test]
fn the_lean_has_a_limit() {
    let look = CursorLook {
        cursor_sway: 2.0,
        ..CursorLook::default()
    };
    let limit = std::f64::consts::PI / 18.0;
    let path = path(walk(), &look);
    let leans: Vec<f64> = (0..1000)
        .filter_map(|n| path.at(&at(f64::from(n) * 10.0)))
        .map(|pose| pose.lean)
        .collect();
    let most = leans.iter().copied().fold(0.0, f64::max);
    let least = leans.iter().copied().fold(0.0, f64::min);
    assert!(most <= limit && least >= -limit, "{least} {most}");
    // It uses the whole range here
    assert!(most > limit * 0.9 && least < -limit * 0.9, "{least} {most}");
}

/// U-U21-4: a click shrinks the cursor and lets it back within 230 ms; a held button keeps it small. Covers: [F-RL-LK-05]
#[test]
fn a_click_bounces() {
    let press = |time, interaction| Sample {
        mouse_button: Some(1),
        ..Sample::new(time, 0.5, 0.5, interaction)
    };
    let samples = vec![
        moved(0.0, 0.5, 0.5),
        press(1000.0, Interaction::Click),
        press(1050.0, Interaction::MouseUp),
        press(3000.0, Interaction::Click),
        press(5000.0, Interaction::MouseUp),
    ];
    let path = path(samples, &CursorLook::default());
    let size = |ms: f64| path.at(&at(ms)).unwrap().bounce;
    assert_eq!(size(999.0), 1.0);
    // Deepest in the middle: 1 - 0.08 x 2.5
    assert!((size(1115.0) - 0.8).abs() < 1e-9, "{}", size(1115.0));
    assert!((size(1230.0) - 1.0).abs() < 1e-9);
    // Held for two seconds
    assert!((size(4500.0) - 0.8).abs() < 1e-9);
    assert!((size(5115.0) - 1.0).abs() < 1e-9);
}

/// The shape is the last recorded one, but not the one a press carries. Covers: [F-RL-LK-05]
#[test]
fn the_shape_follows_the_recording() {
    // The shape comes with the sample that changed it
    let shaped = |sample: Sample, shape| Sample {
        cursor_shape: Some(shape),
        ..sample
    };
    let samples = vec![
        moved(0.0, 0.5, 0.5),
        shaped(moved(1000.0, 0.5, 0.5), CursorShape::Text),
        shaped(
            Sample::new(2000.0, 0.5, 0.5, Interaction::Click),
            CursorShape::Pointer,
        ),
    ];
    let path = path(samples, &CursorLook::default());
    let shape = |ms: f64| path.at(&at(ms)).unwrap().shape;
    assert_eq!(
        [shape(500.0), shape(1000.0), shape(2500.0)],
        [CursorShape::Arrow, CursorShape::Text, CursorShape::Text]
    );
}

/// The cursor stands at its place where a clip begins, and runs on through a split. Covers: [F-RL-LK-05]
#[test]
fn a_cut_does_not_drag_the_cursor() {
    let clip = |start_ms, end_ms, source| Clip {
        start_ms,
        end_ms,
        source_start_ms: Some(source),
        ..Clip::default()
    };
    let samples = vec![moved(0.0, 0.1, 0.5), moved(5000.0, 0.9, 0.5)];
    let look = CursorLook::default();
    let x = |clips: &[Clip], timeline_ms: f64, source_ms: f64| {
        let moment = Moment {
            output_ms: timeline_ms,
            timeline_ms,
            source_ms,
        };
        CursorPath::new(samples.clone().into(), &look, SIZE, clips, 5000.0)
            .at(&moment)
            .unwrap()
            .x
    };
    // One second in, the recording goes on at its third second: x = 0.1 + 0.8 x 3 / 5
    let cut = [clip(0, 1000, 0), clip(1000, 2000, 3000)];
    assert!((x(&cut, 1000.0, 3000.0) - 0.58).abs() < 1e-9);
    // A split without a cut changes nothing
    let split = [clip(0, 1000, 0), clip(1000, 2000, 1000)];
    let whole = [clip(0, 2000, 0)];
    assert_eq!(x(&split, 1000.0, 1000.0), x(&whole, 1000.0, 1000.0));
    assert!(x(&split, 1000.0, 1000.0) < 0.26 - 0.005, "it trails behind");
}

/// A recording at rest from 1000 ms until `end`, then a movement.
fn pause_until(end: f64) -> IdleTimes {
    let mut samples = vec![moved(0.0, 0.1, 0.1), moved(1000.0, 0.5, 0.5)];
    // Tiny drifts are no movement: two pixels of 1920
    samples.extend(
        (1..)
            .map(|n| f64::from(n) * 33.0)
            .take_while(|t| *t < end - 1000.0)
            .map(|t| moved(1000.0 + t, 0.5 + 0.0005 * (t / 100.0).sin(), 0.5)),
    );
    samples.push(moved(end, 0.7, 0.5));
    IdleTimes::new(&samples, &IdleHide::default(), 9.0 / 16.0)
}

/// U-U22-1, U-U22-3 and U-U22-5: three still seconds hide the cursor from 2500 to 2800 ms, whatever was asked before, and the next
/// movement brings it back in 150 ms. Covers: [F-RL-LK-06]
#[test]
fn a_long_pause_hides_the_cursor() {
    // The very first question is a seek into the pause
    assert_eq!(pause_until(4000.0).opacity(1000.0 + 2900.0), 0.0);
    let idle = pause_until(4000.0);
    assert_eq!(idle.opacity(1000.0 + 2500.0), 1.0);
    let half = idle.opacity(1000.0 + 2650.0);
    assert!((half - 0.5).abs() < 1e-9, "{half}");
    assert_eq!(idle.opacity(1000.0 + 2800.0), 0.0);
    // The movement
    assert_eq!(idle.opacity(4000.0), 0.0);
    let half = idle.opacity(4075.0);
    assert!((half - 0.5).abs() < 1e-9, "{half}");
    assert_eq!(idle.opacity(4150.0), 1.0);
}

/// U-U22-2: a pause of a second and a half hides nothing; a held button or the switch prevents it. Covers: [F-RL-LK-06]
#[test]
fn a_short_pause_and_a_held_button_hide_nothing() {
    let shown = |idle: &IdleTimes, until: u32| (0..until).all(|t| idle.opacity(f64::from(t) * 10.0) == 1.0);
    // A pause of 2.5 s, a button held for 9 s, and hiding switched off
    assert!(shown(&pause_until(2500.0), 250));
    let press = |time, interaction| Sample {
        mouse_button: Some(1),
        ..Sample::new(time, 0.5, 0.5, interaction)
    };
    let held = vec![
        press(0.0, Interaction::Click),
        moved(33.0, 0.5, 0.5),
        moved(8000.0, 0.5, 0.5),
        press(9000.0, Interaction::MouseUp),
    ];
    assert!(shown(&IdleTimes::new(&held, &IdleHide::default(), 0.5625), 900));
    let off = IdleHide {
        enabled: false,
        ..IdleHide::default()
    };
    assert!(shown(&IdleTimes::new(&[moved(0.0, 0.5, 0.5)], &off, 0.5625), 900));
}

/// U-U22-4: the settings keep to their limits. Covers: [F-RL-LK-06]
#[test]
fn the_hiding_settings_have_limits() {
    // The same number for all times, so one call tests every limit
    let set = |ms: f64, px: f64| {
        IdleHide {
            enabled: true,
            idle_threshold_ms: ms,
            fade_delay_ms: ms,
            fade_duration_ms: ms,
            movement_tolerance_px: px,
        }
        .normalized()
    };
    let values = |idle: IdleHide| {
        [
            idle.idle_threshold_ms,
            idle.fade_delay_ms,
            idle.fade_duration_ms,
            idle.movement_tolerance_px,
        ]
    };
    assert_eq!(values(set(-1.0, -1.0)), [500.0, 0.0, 100.0, 0.0]);
    assert_eq!(values(set(1e6, 1e6)), [10_000.0, 2000.0, 1000.0, 10.0]);
}

/// U-U24-1 and U-U24-2: with the way back the last frame has the cursor of the first one; without it the path is as recorded.
/// Covers: [F-RL-LK-15]
#[test]
fn the_way_back_ends_where_the_video_began() {
    let look = CursorLook {
        loop_cursor: true,
        ..CursorLook::default()
    };
    let plain = path(walk(), &CursorLook::default());
    let back = path(walk(), &look);
    let (first, last) = (back.at(&at(0.0)).unwrap(), back.at(&at(10_000.0)).unwrap());
    assert_eq!((first.x, first.y, first.shape), (last.x, last.y, last.shape));
    let end = plain.at(&at(10_000.0)).unwrap();
    assert!((first.x - end.x).hypot(first.y - end.y) * 1920.0 > 100.0);
    // On its way, and before the last 670 ms as recorded
    let half = back.at(&at(9450.0)).unwrap();
    assert!((half.x - first.x).hypot(half.y - first.y) > 0.01 && half != plain.at(&at(9450.0)).unwrap());
    assert_eq!(back.at(&at(9320.0)), plain.at(&at(9320.0)));
    // Too short for a way back
    assert_eq!(way_back(600.0, 600.0), 0.0);
}
