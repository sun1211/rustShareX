//! The telemetry file, the clamps, the limit and the pause clock (plan v8 card K-01, spec `Recordly-analysis.md` §5.2).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use sx_cursor_telemetry::{
    CursorShape, Interaction, MAX_POINTER_SAMPLES, PauseClock, SAMPLE_INTERVAL_MS, Sample, append, from_json,
    from_lines, map_button, normalize, telemetry_path, to_json, to_lines,
};

fn clicks() -> String {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/studio/clicks.cursor.json"
    );
    std::fs::read_to_string(path).unwrap()
}

/// Covers: [F-RL-REC-03]
#[test]
fn t_k01_1_the_fixture_survives_a_round_trip() {
    let read = from_json(&clicks()).unwrap();
    // The hand-written fixture: presses at 1000, 1200, 4000 and 8000 ms and one mark-zoom at 6000 ms
    let presses: Vec<f64> = read
        .iter()
        .filter(|s| s.interaction == Some(Interaction::Click))
        .map(|s| s.time_ms)
        .collect();
    assert_eq!(presses, [1000.0, 1200.0, 4000.0, 8000.0]);
    let zooms: Vec<f64> = read
        .iter()
        .filter(|s| s.interaction == Some(Interaction::ManualZoom))
        .map(|s| s.time_ms)
        .collect();
    assert_eq!(zooms, [6000.0]);
    let text = to_json(&read);
    assert_eq!(from_json(&text).unwrap(), read);
    // The names in the file are the contract, not just that our own reader agrees with our writer
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(json["version"], 2);
    let press = json["samples"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["interactionType"] == "click")
        .unwrap();
    assert_eq!(
        (press["timeMs"].as_f64(), &press["mouseButton"]),
        (Some(1000.0), &1.into())
    );
    assert!(press.get("cursorVisible").is_none());
}

/// Covers: [F-RL-REC-03]
#[test]
fn t_k01_2_numbers_outside_their_range_are_clamped() {
    let nan = Sample::new(-5.0, f64::NAN, 2.0, Interaction::Move);
    let got = normalize(vec![nan]);
    assert_eq!((got[0].time_ms, got[0].cx, got[0].cy), (0.0, 0.5, 1.0));
    // The same through the file; a missing or wrongly typed position is the middle
    let read =
        from_json(r#"{"version":2,"samples":[{"timeMs":1,"cx":-1,"cy":"x"},{"timeMs":2,"cx":2}]}"#).unwrap();
    assert_eq!((read[0].cx, read[0].cy), (0.0, 0.5));
    assert_eq!((read[1].cx, read[1].cy), (1.0, 0.5));
}

/// Covers: [F-RL-REC-03]
#[test]
fn t_k01_3_the_limit_drops_only_pointer_samples() {
    assert_eq!(MAX_POINTER_SAMPLES, 108_000);
    let mut all: Vec<Sample> = (0..108_005)
        .map(|i| Sample::new(f64::from(i), 0.5, 0.5, Interaction::Move))
        .collect();
    // Both kinds that are always kept come after the limit is reached
    all.push(Sample::new(200_000.0, 0.5, 0.5, Interaction::ManualZoom));
    all.push(Sample {
        cursor_visible: Some(false),
        ..Sample::new(200_001.0, 0.5, 0.5, Interaction::Move)
    });
    let kept = normalize(all);
    assert_eq!(kept.len(), 108_002);
    assert_eq!(kept[107_999].time_ms, 107_999.0);
    assert_eq!(kept[108_000].interaction, Some(Interaction::ManualZoom));
    assert_eq!(kept[108_001].cursor_visible, Some(false));
}

/// Covers: [F-RL-REC-04]
#[test]
fn t_k01_4_paused_time_is_not_recording_time() {
    // 1000 ms of recording, 2000 ms of pause, 500 ms of recording
    let mut clock = PauseClock::start(10_000.0);
    clock.pause(11_000.0);
    assert!(clock.is_paused());
    assert_eq!(clock.now_ms(12_500.0), 1000.0);
    clock.resume(13_000.0);
    assert_eq!(clock.now_ms(13_500.0), 1500.0);
    // A second pause and resume without a pause change nothing
    clock.resume(14_000.0);
    assert_eq!(clock.now_ms(14_000.0), 2000.0);
    clock.pause(14_000.0);
    clock.pause(15_000.0);
    assert_eq!(clock.now_ms(16_000.0), 2000.0);
    // Before the start there is no negative time
    assert_eq!(PauseClock::start(500.0).now_ms(400.0), 0.0);
}

/// Covers: [F-RL-REC-03]
#[test]
fn t_k01_5_a_bare_array_and_an_empty_object_are_accepted() {
    let read =
        from_json(r#"[{"timeMs":40,"cx":0.1,"cy":0.2,"interactionType":"right-click","mouseButton":2}]"#)
            .unwrap();
    assert_eq!(read.len(), 1);
    assert_eq!(
        (read[0].interaction, read[0].mouse_button),
        (Some(Interaction::RightClick), Some(2))
    );
    assert!(from_json("{}").unwrap().is_empty());
    // Text that is not JSON is the one failure
    assert!(from_json("{\"samples\":[").is_err());
}

/// Covers: [F-RL-REC-03]
#[test]
fn t_k01_6_unknown_names_keep_the_sample() {
    let read = from_json(
        r#"{"samples":[{"timeMs":9,"interactionType":"hover","cursorType":"spinner","mouseButton":7},
            {"timeMs":3,"interactionType":"double-click","cursorType":"resize-nesw"}]}"#,
    )
    .unwrap();
    // Sorted by time; a double click is read as a click (D15)
    assert_eq!(
        (read[0].time_ms, read[0].interaction),
        (3.0, Some(Interaction::Click))
    );
    assert_eq!(read[0].cursor_shape, Some(CursorShape::ResizeNesw));
    assert_eq!(
        (read[1].interaction, read[1].cursor_shape, read[1].mouse_button),
        (None, None, None)
    );
}

/// Covers: [F-RL-REC-03]
#[test]
fn the_names_and_numbers_of_the_format() {
    // Spec: the 12 shapes in the order that is the index contract
    let names: Vec<_> = CursorShape::ALL
        .iter()
        .map(|s| serde_json::to_value(s).unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "arrow",
            "text",
            "pointer",
            "crosshair",
            "open-hand",
            "closed-hand",
            "resize-ew",
            "resize-ns",
            "not-allowed",
            "move",
            "resize-nwse",
            "resize-nesw"
        ]
    );
    assert_eq!(SAMPLE_INTERVAL_MS, 33);
    assert_eq!(
        [map_button(1), map_button(2), map_button(3), map_button(4)],
        [
            Some(Interaction::Click),
            Some(Interaction::RightClick),
            Some(Interaction::MiddleClick),
            None
        ]
    );
    assert_eq!(telemetry_path("/r/a.mkv"), "/r/a.mkv.cursor.json");
}

/// Covers: [F-RL-REC-03]
#[test]
fn a_line_that_a_crash_cut_short_loses_only_itself() {
    let samples = from_json(&clicks()).unwrap();
    let mut text = to_lines(&samples);
    assert_eq!(from_lines(&text), samples);
    // The process died in the middle of the last line
    text.push_str("{\"timeMs\":99999,\"cx\":0.");
    assert_eq!(from_lines(&text), samples);
}

/// U-U20-2: the second recording starts after the first one, and a 4:3 picture in the middle of a 16:9 one keeps its places.
/// Covers: [F-RL-TL-11]
#[test]
fn a_second_recording_is_shifted_in_time_and_place() {
    let first = vec![
        Sample::new(0.0, 0.1, 0.1, Interaction::Move),
        // Written after the last picture
        Sample::new(2010.0, 0.2, 0.2, Interaction::Move),
    ];
    let second = [
        Sample::new(0.0, 0.0, 0.0, Interaction::Move),
        Sample::new(500.0, 1.0, 0.75, Interaction::Click),
    ];
    let all = append(first, &second, 2000.0, (0.75, 1.0));
    let seen: Vec<_> = all
        .iter()
        .map(|s| (s.time_ms, s.cx, s.cy, s.interaction))
        .collect();
    assert_eq!(
        seen,
        [
            (0.0, 0.1, 0.1, Some(Interaction::Move)),
            (2000.0, 0.125, 0.0, Some(Interaction::Move)),
            (2500.0, 0.875, 0.75, Some(Interaction::Click)),
        ]
    );
}
