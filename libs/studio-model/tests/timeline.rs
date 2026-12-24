//! What the user can do on the timeline (plan v8 U-12 to U-19), against `Recordly-analysis.md` §4.2, §5 and §6.1 and `$RL`
//! `docs/timeline-sequence.md`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use serde_json::json;
use sx_cursor_telemetry::{Interaction, Sample, from_json};
use sx_studio_model::{
    AnnotationKind, AudioRegion, Clip, Edge, Editor, Footage, History, PlaceError, Project, Selection,
    SpeedRegion, SuggestStatus, ZoomMotion, ZoomRegion, effective_speed, output_duration, output_to_timeline,
    suggest_zooms, timeline_to_output, to_srt, to_vtt, usual_length,
};

fn fixture(name: &str) -> String {
    let path = format!("{}/../../fixtures/studio/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(path).unwrap()
}

fn clip(id: &str, start_ms: i64, end_ms: i64, source: i64, speed: f64) -> Clip {
    Clip {
        id: id.into(),
        start_ms,
        end_ms,
        source_start_ms: Some(source),
        speed,
        ..Clip::default()
    }
}

fn zoom(id: &str, start_ms: i64, end_ms: i64) -> ZoomRegion {
    ZoomRegion {
        id: id.into(),
        start_ms,
        end_ms,
        ..ZoomRegion::default()
    }
}

/// Three clips of a second each from 0, 5000 and 8000 ms of the recording.
fn three() -> Editor {
    Editor {
        clips: vec![
            clip("a", 0, 1000, 0, 1.0),
            clip("b", 1000, 2000, 5000, 1.0),
            clip("c", 2000, 3000, 8000, 1.0),
        ],
        ..Editor::default()
    }
}

/// Name, start, end and source start of every clip.
fn places(editor: &Editor) -> Vec<(&str, i64, i64, i64)> {
    editor
        .clips
        .iter()
        .map(|clip| (clip.id.as_str(), clip.start_ms, clip.end_ms, clip.source_start()))
        .collect()
}

/// U-U12-1. Covers: [F-RL-TL-01][F-RL-TL-02]
#[test]
fn the_right_half_goes_on_where_the_left_one_stops() {
    let mut editor = Editor {
        clips: vec![clip("a", 0, 1000, 300, 2.0)],
        ..Editor::default()
    };
    let right = editor.split_clip(500).unwrap();
    assert_eq!(
        places(&editor),
        [("a", 0, 500, 300), (right.as_str(), 500, 1000, 1300)]
    );
    // At a cut and behind the end there is nothing to split
    assert_eq!(editor.split_clip(500), None);
    assert_eq!(editor.split_clip(1000), None);
}

/// U-U12-2. Covers: [F-RL-TL-01][F-RL-TL-02]
#[test]
fn trimming_the_start_moves_the_footage_and_not_the_clip() {
    let mut editor = Editor {
        clips: vec![clip("a", 0, 1000, 0, 1.0), clip("b", 1000, 2000, 4000, 2.0)],
        ..Editor::default()
    };
    assert!(editor.trim_clip(1300, Edge::Start));
    assert_eq!(places(&editor), [("a", 0, 1000, 0), ("b", 1000, 1700, 4600)]);
    assert!(editor.trim_clip(400, Edge::End));
    assert_eq!(places(&editor), [("a", 0, 400, 0), ("b", 400, 1100, 4600)]);
    // Less than 100 ms would be left
    assert!(!editor.trim_clip(99, Edge::End));
    assert!(!editor.trim_clip(1001, Edge::Start));
    assert_eq!(places(&editor), [("a", 0, 400, 0), ("b", 400, 1100, 4600)]);
}

/// U-U12-3. Covers: [F-RL-TL-01]
#[test]
fn a_moved_clip_keeps_its_footage() {
    let mut editor = three();
    assert!(editor.move_clip("c", 0));
    assert_eq!(
        places(&editor),
        [
            ("c", 0, 1000, 8000),
            ("a", 1000, 2000, 0),
            ("b", 2000, 3000, 5000)
        ]
    );
    // Behind the last place is the last place
    assert!(editor.move_clip("c", 9));
    assert_eq!(places(&editor), places(&three()));
    assert!(!editor.move_clip("gone", 0));
}

/// U-U12-4. Covers: [F-RL-TL-01]
#[test]
fn a_clip_cannot_show_footage_that_is_not_there() {
    let mut editor = Editor {
        clips: vec![clip("a", 0, 1000, 500, 2.0), clip("b", 1000, 2000, 5000, 1.0)],
        ..Editor::default()
    };
    // 500 ms before it at double speed are 250 ms on the timeline
    assert!(editor.resize_clip("a", Edge::Start, -5000, 6200));
    assert_eq!(places(&editor), [("a", 0, 1250, 0), ("b", 1250, 2250, 5000)]);
    // The recording ends at 6200
    assert!(editor.resize_clip("b", Edge::End, 5000, 6200));
    assert_eq!(places(&editor)[1], ("b", 1250, 2450, 5000));
    // Never shorter than 100 ms
    assert!(editor.resize_clip("b", Edge::End, -5000, 6200));
    assert_eq!(places(&editor)[1], ("b", 1250, 1350, 5000));
    // Bounds of its own footage in a combined recording count more than its ends
    editor.clips[1].source_min_ms = Some(4900);
    editor.clips[1].source_max_ms = Some(5300);
    assert!(editor.resize_clip("b", Edge::Start, -5000, 6200));
    assert!(editor.resize_clip("b", Edge::End, 5000, 6200));
    assert_eq!(places(&editor)[1], ("b", 1250, 1650, 4900));
}

/// U-U12-5. Covers: [F-RL-TL-01]
#[test]
fn only_clips_that_continue_each_other_are_merged() {
    let mut editor = Editor {
        clips: vec![clip("a", 0, 3000, 0, 1.0)],
        ..Editor::default()
    };
    let b = editor.split_clip(1000).unwrap();
    let c = editor.split_clip(2000).unwrap();
    // The one between them is missing
    assert!(!editor.merge_clips(&["a", &c]));
    let split = editor.clone();
    // Any difference in how they play
    for change in [
        (|clip: &mut Clip| clip.speed = 2.0) as fn(&mut Clip),
        |clip| clip.muted = true,
        |clip| clip.show_source_audio = true,
        |clip| clip.source_start_ms = Some(1002),
        |clip| clip.source_max_ms = Some(2000),
    ] {
        let mut other = split.clone();
        change(&mut other.clips[1]);
        assert!(!other.merge_clips(&["a", &b]), "{:?}", other.clips[1]);
    }
    let mut other = split.clone();
    let sound = serde_json::from_str(r#"{"mic":{"volume":0.5}}"#).unwrap();
    other.source_audio_track_settings_by_clip.insert(b.clone(), sound);
    assert!(!other.merge_clips(&["a", &b]));
    assert!(editor.merge_clips(&["a", &b, &c]));
    assert_eq!(places(&editor), [("a", 0, 3000, 0)]);
}

/// U-U12-6. Covers: [F-RL-TL-01]
#[test]
fn a_deleted_clip_leaves_no_gap() {
    let mut editor = three();
    assert!(editor.delete_clip("b"));
    assert_eq!(places(&editor), [("a", 0, 1000, 0), ("c", 1000, 2000, 8000)]);
    assert!(editor.delete_clip("a"));
    // Without any clip the timeline would be the whole recording again
    assert!(!editor.delete_clip("c"));
}

/// U-U12-7. Covers: [F-RL-TL-01][F-RL-TL-02]
#[test]
fn double_speed_halves_the_clip() {
    let mut editor = three();
    assert!(editor.set_clip_speed("b", 2.0));
    assert_eq!(
        places(&editor),
        [
            ("a", 0, 1000, 0),
            ("b", 1000, 1500, 5000),
            ("c", 1500, 2500, 8000)
        ]
    );
    // It still shows the same footage
    assert_eq!(editor.clips[1].source_end(), 6000);
    assert!(!editor.set_clip_speed("b", 0.0));
    assert!(!editor.set_clip_speed("b", f64::NAN));
}

/// What lies over the clips stays on its footage. Covers: [F-RL-TL-01]
#[test]
fn effects_follow_their_footage() {
    let mut editor = three();
    editor.zooms = vec![zoom("over the cut", 800, 1200), zoom("gone", 1300, 1700)];
    editor.audio = vec![AudioRegion {
        id: "music".into(),
        start_ms: 2100,
        end_ms: 9000,
        ..AudioRegion::default()
    }];
    let ripple = |change: fn(&mut Editor)| {
        let mut editor = editor.clone();
        change(&mut editor);
        let zooms: Vec<(String, i64, i64)> = editor
            .zooms
            .iter()
            .map(|zoom| (zoom.id.clone(), zoom.start_ms, zoom.end_ms))
            .collect();
        (zooms, (editor.audio[0].start_ms, editor.audio[0].end_ms))
    };
    let named = |id: &str, start, end| (id.to_owned(), start, end);
    // The rest of the zoom over the cut, none over footage that is gone; the sound keeps its length
    assert_eq!(
        ripple(|editor| assert!(editor.delete_clip("b"))),
        (vec![named("over the cut", 800, 1000)], (1100, 8000))
    );
    // The footage of the zoom comes apart: a over 1000..2000, b over 0..1000
    assert_eq!(
        ripple(|editor| assert!(editor.move_clip("b", 0))),
        (
            vec![
                named("over the cut", 0, 200),
                named("over the cut-part-1", 1800, 2000),
                named("gone", 300, 700)
            ],
            (2100, 9000)
        )
    );
    assert_eq!(
        ripple(|editor| assert!(editor.set_clip_speed("a", 2.0))),
        (
            vec![named("over the cut", 400, 700), named("gone", 800, 1200)],
            (1600, 8500)
        )
    );
}

/// U-U13-1, U-U13-2. Covers: [F-RL-TL-03]
#[test]
fn a_zoom_is_added_where_there_is_room() {
    let mut editor = Editor::default();
    let first = editor.add_zoom(2000, 20_000).unwrap();
    let added = &editor.zooms[0];
    assert_eq!((added.start_ms, added.end_ms, added.depth), (2000, 3000, 3));
    // Up to the next one, and not when almost nothing is left or something is there
    editor.add_zoom(1500, 20_000).unwrap();
    assert_eq!((editor.zooms[1].start_ms, editor.zooms[1].end_ms), (1500, 2000));
    assert_ne!(editor.zooms[1].id, first);
    // Inside a zoom, too near to the next one, behind the end and before the start
    for full in [2500, 1450, 20_000, -1] {
        assert_eq!(editor.add_zoom(full, 20_000), Err(PlaceError::NoSpace), "{full}");
    }
    assert_eq!(
        [
            usual_length(0),
            usual_length(1000),
            usual_length(20_000),
            usual_length(3_600_000)
        ],
        [1000, 100, 1000, 30_000]
    );
}

/// U-U13-3. Covers: [F-RL-TL-03]
#[test]
fn zooms_stop_at_their_neighbours() {
    // Three zooms with gaps between them
    let start = Editor {
        zooms: vec![
            zoom("a", 1000, 2000),
            zoom("b", 3000, 4000),
            zoom("c", 6000, 7000),
        ],
        ..Editor::default()
    };
    let changed = |change: &dyn Fn(&mut Editor) -> Result<(), PlaceError>| {
        let mut editor = start.clone();
        change(&mut editor).unwrap();
        (editor.zooms[1].start_ms, editor.zooms[1].end_ms)
    };
    assert_eq!(
        changed(&|e| e.resize_zoom("b", Edge::End, 6500, 9000)),
        (3000, 6000)
    );
    assert_eq!(
        changed(&|e| e.resize_zoom("b", Edge::Start, 1500, 9000)),
        (2000, 4000)
    );
    // Never shorter than the shortest block, never over a neighbour
    assert_eq!(changed(&|e| e.resize_zoom("b", Edge::End, 0, 9000)), (3000, 3100));
    assert_eq!(changed(&|e| e.move_zoom("b", 9000, 9000)), (5000, 6000));
    assert_eq!(changed(&|e| e.move_zoom("b", 0, 9000)), (2000, 3000));
    let mut editor = start.clone();
    editor.move_zoom("c", 90_000, 9000).unwrap();
    assert_eq!((editor.zooms[2].start_ms, editor.zooms[2].end_ms), (8000, 9000));
    assert_eq!(editor.move_zoom("gone", 0, 9000), Err(PlaceError::Missing));
    assert!(editor.delete_zoom("a"));
    editor.clear_zooms();
    assert!(editor.zooms.is_empty());
}

/// U-U13-4, U-U13-5. Covers: [F-RL-TL-03]
#[test]
fn only_six_depths_exist() {
    let mut editor = Editor {
        zooms: vec![zoom("a", 1000, 2000)],
        ..Editor::default()
    };
    // There are depths 1 to 6
    assert_eq!(editor.set_zoom_depth("a", 7), Err(PlaceError::BadValue));
    assert_eq!(editor.set_zoom_depth("a", 0), Err(PlaceError::BadValue));
    assert_eq!(editor.zooms[0].scale(), 1.8);
    editor.set_zoom_depth("a", 6).unwrap();
    assert_eq!(editor.zooms[0].scale(), 5.0);
}

/// The clicks of the fixture without the mark at 6000 ms.
fn clicks() -> Vec<Sample> {
    let mut samples = from_json(&fixture("clicks.cursor.json")).unwrap();
    samples.retain(|sample| sample.interaction != Some(Interaction::ManualZoom));
    samples
}

fn spans(found: &[sx_studio_model::Suggested]) -> Vec<(i64, i64)> {
    found.iter().map(|one| (one.start_ms, one.end_ms)).collect()
}

/// U-U14-1: the presses at 1000 and 1200 share a zoom, those at 4000 and 8000 have their own; each lasts as long as
/// the way into and out of it (1522.6 and 1015.1 ms), with the press in the middle where there is room. Covers: [F-RL-TL-04]
#[test]
fn clicks_become_zooms() {
    let (status, found) = suggest_zooms(&clicks(), &[], &[], &ZoomMotion::default(), 10_000);
    assert_eq!(status, SuggestStatus::Ok);
    assert_eq!(found.len(), 3, "{found:?}");
    // The first cannot begin earlier, the second waits half a second after it, the third has 1268.8 on both sides of 8000
    assert_eq!(spans(&found), [(0, 2538), (3038, 5575), (6731, 9269)]);
    let focus: Vec<(f64, f64)> = found.iter().map(|one| (one.focus.cx, one.focus.cy)).collect();
    assert_eq!(focus, [(0.25, 0.25), (0.75, 0.5), (0.5, 0.75)]);
}

/// The hotkey marks a zoom of its own; near a click it says where to look. Covers: [F-RL-TL-04][F-RL-REC-06]
#[test]
fn a_mark_anchors_a_zoom() {
    let samples = from_json(&fixture("clicks.cursor.json")).unwrap();
    // Between close ones there is half a second, and each has at least half a second around its press
    let (_, found) = suggest_zooms(&samples, &[], &[], &ZoomMotion::default(), 10_000);
    assert_eq!(
        spans(&found),
        [(0, 2538), (3038, 5000), (5500, 7000), (7500, 10_000)]
    );
    // A mark near a click takes its place
    let mut near = clicks();
    near.push(Sample::new(4300.0, 0.1, 0.9, Interaction::ManualZoom));
    let (_, found) = suggest_zooms(&near, &[], &[], &ZoomMotion::default(), 10_000);
    assert_eq!(found.len(), 3);
    assert_eq!((found[1].focus.cx, found[1].focus.cy), (0.1, 0.9));
}

/// U-U14-2, U-U14-6. Covers: [F-RL-TL-04]
#[test]
fn every_piece_of_footage_has_its_own_zooms() {
    // 3500..5000 is cut away, and so is the click at 4000
    let cut = [clip("a", 0, 3500, 0, 1.0), clip("b", 3500, 8500, 5000, 1.0)];
    let (_, found) = suggest_zooms(&clicks(), &cut, &[], &ZoomMotion::default(), 8500);
    assert_eq!(spans(&found), [(0, 2538), (5231, 7769)]);
    // The same second and a half twice, the second time at double speed
    let twice = [clip("a", 0, 3000, 3000, 1.0), clip("b", 3000, 4500, 3000, 2.0)];
    let (_, found) = suggest_zooms(&clicks(), &twice, &[], &ZoomMotion::default(), 4500);
    assert_eq!(spans(&found), [(0, 2500), (3000, 4500)]);
}

/// U-U14-3, U-U14-4, U-U14-5. Covers: [F-RL-TL-04]
#[test]
fn a_search_without_result_says_why() {
    let status = |samples: &[Sample], zooms: &[ZoomRegion]| {
        suggest_zooms(samples, &[], zooms, &ZoomMotion::default(), 10_000)
    };
    assert_eq!(status(&[], &[]), (SuggestStatus::NoTelemetry, Vec::new()));
    let moves: Vec<Sample> = clicks()
        .into_iter()
        .filter(|sample| sample.interaction == Some(Interaction::Move))
        .collect();
    assert_eq!(status(&moves, &[]), (SuggestStatus::NoInteractions, Vec::new()));
    assert_eq!(
        status(&clicks(), &[zoom("all", 0, 10_000)]),
        (SuggestStatus::NoSlots, Vec::new())
    );
    // Only the click under the zoom that is there is left out
    let (status, found) = status(&clicks(), &[zoom("one", 3900, 4000)]);
    assert_eq!((status, found.len()), (SuggestStatus::Ok, 2));
}

/// U-U15-1, U-U15-2. Covers: [F-RL-TL-05]
#[test]
fn a_speed_region_has_one_of_seven_speeds() {
    let mut editor = Editor::default();
    let id = editor.add_speed(1000, 20_000).unwrap();
    assert_eq!(editor.speeds[0].speed, 1.5);
    // Neither a speed in between nor the usual one
    assert_eq!(editor.set_speed(&id, 3.0), Err(PlaceError::BadValue));
    assert_eq!(editor.set_speed(&id, 1.0), Err(PlaceError::BadValue));
    editor.set_speed(&id, 0.25).unwrap();
    assert_eq!(editor.speeds[0].speed, 0.25);
    assert_eq!(editor.add_speed(1500, 20_000), Err(PlaceError::NoSpace));
}

/// U-U15-3. Covers: [F-RL-TL-05]
#[test]
fn a_speed_region_works_on_top_of_the_clip() {
    let clips = [clip("a", 0, 1000, 0, 2.0), clip("b", 1000, 3000, 2000, 1.0)];
    let speeds = [SpeedRegion {
        id: "s".into(),
        start_ms: 500,
        end_ms: 1500,
        speed: 0.5,
    }];
    let at = |t| effective_speed(t, &clips, &speeds);
    assert_eq!(
        [at(499), at(500), at(1000), at(1499), at(1500)],
        [2.0, 1.0, 0.5, 0.5, 1.0]
    );
    // The second at half speed takes two
    assert_eq!(output_duration(&speeds, 3000), 4000.0);
    // Both ways, before, inside and after the region
    for (output, timeline) in [
        (0.0, 0.0),
        (400.0, 400.0),
        (1500.0, 1000.0),
        (2500.0, 1500.0),
        (4000.0, 3000.0),
    ] {
        assert_eq!(output_to_timeline(output, &speeds, 3000), timeline);
        assert_eq!(timeline_to_output(timeline, &speeds, 3000), output);
    }
}

/// U-U16-1. Covers: [F-RL-TL-06]
#[test]
fn a_new_annotation_has_the_defaults_and_lies_in_front() {
    let mut editor = Editor::default();
    editor
        .add_annotation(AnnotationKind::Text, "Hello", 0, 20_000)
        .unwrap();
    let arrow = editor
        .add_annotation(AnnotationKind::Figure, "", 500, 20_000)
        .unwrap();
    let (text, figure) = (&editor.annotations[0], &editor.annotations[1]);
    assert_eq!((text.position.x, text.position.y), (50.0, 50.0));
    assert_eq!((text.size.width, text.size.height), (30.0, 20.0));
    assert_eq!((text.blur_intensity, text.figure_data.as_ref()), (20.0, None));
    let data = figure.figure_data.as_ref().unwrap();
    assert_eq!((data.color.as_str(), data.stroke_width), ("#2563EB", 4.0));
    // The row of the text is taken at this time
    assert_eq!((text.track_index, figure.track_index), (0, 1));
    assert!(figure.z_index > text.z_index);
    assert!(editor.order_annotation(&arrow, false));
    assert!(editor.annotations[1].z_index < editor.annotations[0].z_index);
    // Its row has room only after the text
    assert_eq!(
        editor.move_annotation(&arrow, 200, Some(0), 20_000),
        Err(PlaceError::NoSpace)
    );
    editor.move_annotation(&arrow, 1000, Some(0), 20_000).unwrap();
    assert_eq!(
        (editor.annotations[1].track_index, editor.annotations[1].start_ms),
        (0, 1000)
    );
}

/// U-U16-4 for the file: a stored block that begins 110 % to the right and above the picture stays there. Covers: [F-RL-TL-06]
#[test]
fn a_stored_annotation_may_lie_outside_the_picture() {
    let editor = Editor::from_value(&json!({
        "annotationRegions": [
            { "id": "a", "startMs": 0, "endMs": 1000, "position": { "x": 110.0, "y": -10.0 } }
        ]
    }));
    let place = editor.annotations[0].position;
    assert_eq!((place.x, place.y), (110.0, -10.0));
}

/// U-U17-2. Covers: [F-RL-TL-07]
#[test]
fn a_moved_sound_keeps_its_length() {
    let mut editor = Editor::default();
    let id = editor.add_audio("/music.wav", 3000, 1000, 10_000).unwrap();
    editor.move_audio(&id, 5000, None, 10_000).unwrap();
    assert_eq!((editor.audio[0].start_ms, editor.audio[0].end_ms), (5000, 8000));
    editor.move_audio(&id, 9500, None, 10_000).unwrap();
    assert_eq!((editor.audio[0].start_ms, editor.audio[0].end_ms), (7000, 10_000));
    // A second one at the same time gets a row of its own
    editor.add_audio("/other.wav", 3000, 7000, 10_000).unwrap();
    assert_eq!(editor.audio[1].track_index, 1);
}

/// "one two three" from 1000 to 4000 ms, a second a word.
fn spoken() -> Editor {
    let mut editor = Editor::default();
    editor.add_caption(1000, 4000, "one two three");
    editor
}

/// U-U18-1, U-U18-2. Covers: [F-RL-TL-08]
#[test]
fn a_caption_is_split_between_words_and_merged_again() {
    // Three words of a second each
    let mut editor = spoken();
    let id = editor.captions[0].id.clone();
    let words = editor.captions[0].timed_words();
    let right = editor.split_caption(&id, 2900).unwrap();
    let cues: Vec<(&str, i64, i64)> = editor
        .captions
        .iter()
        .map(|cue| (cue.text.as_str(), cue.start_ms, cue.end_ms))
        .collect();
    assert_eq!(cues, [("one two", 1000, 3000), ("three", 3000, 4000)]);
    // A single word has no gap, the last caption no next one
    assert_eq!(editor.split_caption(&right, 3500), None);
    assert!(!editor.merge_caption_with_next(&right));
    assert!(editor.merge_caption_with_next(&id));
    assert_eq!(editor.captions.len(), 1);
    assert_eq!(
        (editor.captions[0].start_ms, editor.captions[0].end_ms),
        (1000, 4000)
    );
    assert_eq!(editor.captions[0].text, "one two three");
    let times = |words: &[sx_studio_model::CaptionWord]| -> Vec<(i64, i64)> {
        words.iter().map(|word| (word.start_ms, word.end_ms)).collect()
    };
    assert_eq!(times(&editor.captions[0].words), times(&words));
}

/// U-U18-3, U-U18-4. Covers: [F-RL-TL-08]
#[test]
fn captions_go_with_their_footage() {
    let mut editor = spoken();
    let shown = |editor: &Editor| -> Vec<(i64, i64)> {
        editor
            .shown_captions()
            .iter()
            .map(|cue| (cue.start_ms, cue.end_ms))
            .collect()
    };
    assert_eq!(shown(&editor), [(1000, 4000)]);
    // Its footage is cut away
    editor.clips = vec![clip("a", 0, 1000, 0, 1.0), clip("b", 1000, 2000, 4000, 1.0)];
    assert_eq!(shown(&editor), []);
    editor.clips = vec![clip("a", 0, 2500, 0, 2.0)];
    assert_eq!(shown(&editor), [(500, 2000)]);
    assert_eq!(editor.shown_captions()[0].words[1].start_ms, 1000);
    // A cut inside it: one piece on each side
    editor.clips = vec![clip("a", 0, 2000, 0, 1.0), clip("b", 2000, 3000, 3000, 1.0)];
    assert_eq!(shown(&editor), [(1000, 2000), (2000, 3000)]);
}

/// Text and time can be corrected. Covers: [F-RL-TL-08]
#[test]
fn an_edited_caption_keeps_the_times_of_its_words() {
    let mut editor = spoken();
    let id = editor.captions[0].id.clone();
    // The first word ends early, which only its own time tells
    editor.captions[0].words = editor.captions[0].timed_words();
    editor.captions[0].words[0].end_ms = 1400;
    assert!(editor.set_caption_text(&id, " One two three "));
    assert_eq!(editor.captions[0].text, "One two three");
    assert_eq!(editor.captions[0].words[0].end_ms, 1400);
    // Another number of words loses the times
    assert!(editor.set_caption_text(&id, "One, two"));
    assert_eq!(editor.captions[0].words[1].start_ms, 2500);
    assert!(editor.retime_caption(&id, 0, 1500));
    let words = &editor.captions[0].words;
    assert_eq!(
        (words[0].end_ms, words[1].start_ms, words[1].end_ms),
        (750, 750, 1500)
    );
    assert!(editor.delete_caption(&id));
    assert!(!editor.delete_caption(&id));
}

fn select(clip: &str) -> Selection {
    Selection {
        clip: Some(clip.into()),
        ..Selection::default()
    }
}

/// U-U19-1, U-U19-2. Covers: [F-RL-TL-10]
#[test]
fn steps_can_be_undone_and_redone() {
    let mut editor = three();
    let mut history = History::new(&editor);
    assert_eq!(history.undo(&mut editor), None);
    editor.delete_clip("b");
    assert!(history.record(&editor, select("a"), false));
    // Selecting is no step, but undo comes back to it
    assert!(!history.record(&editor, select("c"), false));
    // The moves of one drag are one step
    editor.resize_clip("c", Edge::End, -200, 9000);
    assert!(history.record(&editor, select("c"), false));
    editor.resize_clip("c", Edge::End, -200, 9000);
    assert!(history.record(&editor, select("c"), true));
    let last = editor.clone();
    assert_eq!(history.undo(&mut editor), Some(select("c")));
    assert_eq!(places(&editor), [("a", 0, 1000, 0), ("c", 1000, 2000, 8000)]);
    assert!(history.undo(&mut editor).is_some());
    assert_eq!(editor, three());
    assert!(!history.can_undo());
    history.redo(&mut editor);
    history.redo(&mut editor);
    assert_eq!(editor, last);
    assert!(!history.can_redo());
    // A new change after undo: what was undone is gone
    history.undo(&mut editor);
    editor.add_zoom(0, 2000).unwrap();
    history.record(&editor, Selection::default(), false);
    assert_eq!(history.redo(&mut editor), None);
}

/// U-U19-3. Covers: [F-RL-TL-10]
#[test]
fn undo_never_brings_the_gaps_of_an_old_project_back() {
    let mut project = Project::from_json(&fixture("project-gaps-legacy.json")).unwrap();
    let packed = places(&project.editor)
        .into_iter()
        .map(|(id, start, end, source)| (id.to_owned(), start, end, source))
        .collect::<Vec<_>>();
    let mut history = History::new(&project.editor);
    let first = project.editor.clips[0].id.clone();
    assert!(project.editor.set_clip_speed(&first, 2.0));
    history.record(&project.editor, Selection::default(), false);
    history.undo(&mut project.editor);
    let mut end = 0;
    // One after the other, as it was packed
    for ((id, start, stop, source), was) in places(&project.editor).into_iter().zip(&packed) {
        assert_eq!(start, end, "a gap before {id}");
        assert_eq!((id, start, stop, source), (was.0.as_str(), was.1, was.2, was.3));
        end = stop;
    }
}

/// U-U19-4. Covers: [F-RL-TL-10]
#[test]
fn the_history_is_part_of_the_project() {
    let mut editor = three();
    editor.add_caption(0, 500, "Hello there");
    let mut history = History::new(&editor);
    assert_eq!(history.to_value(), None);
    // Three steps, one of them undone
    for id in ["b", "c"] {
        editor.delete_clip(id);
        history.record(&editor, select("a"), false);
    }
    editor.add_zoom(0, 1000).unwrap();
    history.record(&editor, Selection::default(), false);
    history.undo(&mut editor);
    let project = Project {
        video_path: "/v.mkv".into(),
        editor,
        history: history.to_value(),
        ..Project::default()
    };
    let text = project.to_json().unwrap();
    // The caption never changed: once in the project, once in the history
    assert_eq!(text.matches("Hello there").count(), 2);
    let read = Project::from_json(&text).unwrap();
    let mut editor = read.editor;
    let stored = read.history.unwrap();
    let mut loaded = History::from_value(&stored, &editor).unwrap();
    assert_eq!(loaded, history);
    loaded.undo(&mut editor);
    loaded.undo(&mut editor);
    assert_eq!(places(&editor), places(&three()));
    assert_eq!(editor.captions.len(), 1);
    // Another state than the one it was saved with, or damage: no history, the project opens all the same
    assert_eq!(History::from_value(&stored, &editor), None);
    assert_eq!(
        History::from_value(&serde_json::json!({"version": 1}), &editor),
        None
    );
}

/// U-U20-3: an inserted recording goes to the nearest cut, pushes what follows, and neither side can be made longer into the other.
/// Covers: [F-RL-TL-11]
#[test]
fn an_inserted_recording_keeps_to_its_own_footage() {
    let mut editor = Editor {
        clips: vec![clip("a", 0, 1000, 0, 1.0), clip("b", 1000, 3000, 1000, 1.0)],
        zooms: vec![zoom("z", 1500, 2500)],
        ..Editor::default()
    };
    editor.bind_footage(3000);
    // The combined recording: 3 s of the first, 2 s of the second, whose first half second was the countdown
    let footage = Footage {
        min_ms: 3000,
        max_ms: 5000,
        start_ms: 3500,
        end_ms: 5000,
    };
    let id = editor.insert_clip(900, &footage);
    let places = |editor: &Editor| -> Vec<(i64, i64, i64)> {
        let clips = editor.clips.iter();
        clips.map(|c| (c.start_ms, c.end_ms, c.source_start())).collect()
    };
    assert_eq!(
        places(&editor),
        [(0, 1000, 0), (1000, 2500, 3500), (2500, 4500, 1000)]
    );
    assert_eq!((editor.zooms[0].start_ms, editor.zooms[0].end_ms), (3000, 4000));
    // As far as each end goes
    editor.resize_clip(&id, Edge::Start, -9000, 5000);
    editor.resize_clip(&id, Edge::End, 9000, 5000);
    editor.resize_clip("b", Edge::End, 9000, 5000);
    assert_eq!(
        places(&editor),
        [(0, 1000, 0), (1000, 3000, 3000), (3000, 5000, 1000)]
    );
    // At the very end and the very beginning
    let last = editor.insert_clip(99_000, &footage);
    let first = editor.insert_clip(-5, &footage);
    assert_eq!((&editor.clips[4].id, &editor.clips[0].id), (&last, &first));
}

/// U-U38-1: two captions as SubRip and as WebVTT, written by the rules of the formats. Covers: [F-RL-EX-05]
#[test]
fn captions_become_subtitle_files() {
    let mut editor = Editor::default();
    // The later one is written first
    editor.add_caption(3_723_004, 3_724_000, "Tom & <Jerry>");
    editor.add_caption(1000, 2500, "Hello\n\nworld");
    let cues = editor.shown_captions();
    let srt =
        "1\n00:00:01,000 --> 00:00:02,500\nHello\nworld\n\n2\n01:02:03,004 --> 01:02:04,000\nTom & <Jerry>\n";
    assert_eq!(to_srt(&cues), srt);
    let vtt = "WEBVTT\n\n00:00:01.000 --> 00:00:02.500\nHello\nworld\n\n01:02:03.004 --> 01:02:04.000\nTom &amp; &lt;Jerry&gt;\n";
    assert_eq!(to_vtt(&cues), vtt);
}
