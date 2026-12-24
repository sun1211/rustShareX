//! Motion presets, style presets and the sound of the recording per clip (plan v8 U-29 to U-31).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use serde_json::{Map, Value, json};
use sx_studio_model::{
    Clip, Editor, MotionPreset, SourceAudio, StylePresets, TimeRange, WebcamShape, ZoomRegion,
};

/// Every value a motion preset sets: zoom in, zoom out, size, smoothing, stiffness, damping, mass, bounce, bounce length.
fn motion(editor: &Editor) -> [f64; 9] {
    let (zoom, cursor) = (&editor.zoom_motion, &editor.cursor);
    [
        zoom.zoom_in_duration_ms,
        zoom.zoom_out_duration_ms,
        cursor.cursor_size,
        cursor.cursor_smoothing,
        cursor.cursor_spring_stiffness_multiplier,
        cursor.cursor_spring_damping_multiplier,
        cursor.cursor_spring_mass_multiplier,
        cursor.cursor_click_bounce,
        cursor.cursor_click_bounce_duration,
    ]
}

fn near(editor: &Editor, wanted: [f64; 9]) {
    let now = motion(editor);
    let same = now.iter().zip(wanted).all(|(a, b)| (a - b).abs() < 1e-3);
    assert!(same, "{now:?} {wanted:?}");
}

/// U-U29-1, U-U29-2: the values of both presets, which are recognised again, also after the project was saved.
/// Covers: [F-RL-LK-10]
#[test]
fn a_motion_preset_sets_its_values_and_is_recognised() {
    let mut editor = Editor::default();
    editor.apply_motion(MotionPreset::Focused);
    near(
        &editor,
        [200.0, 285.714_286, 2.5, 0.67, 1.35, 0.79, 1.29, 2.5, 230.0],
    );
    assert_eq!(editor.motion_preset(), Some(MotionPreset::Focused));
    editor.apply_motion(MotionPreset::Cinematic);
    // Stiffness 1.35 x 0.49, damping 0.79 x 0.7
    near(
        &editor,
        [
            285.714_286,
            408.163_265,
            2.5,
            0.67,
            0.6615,
            0.553,
            1.29,
            2.5,
            230.0,
        ],
    );
    let stored = Editor::from_value(&serde_json::to_value(&editor).unwrap());
    assert_eq!(stored.motion_preset(), Some(MotionPreset::Cinematic));
}

/// U-U29-3, U-U29-4: the values of the old preset "Smooth" are Cinematic; a changed value belongs to no preset.
/// Covers: [F-RL-LK-10]
#[test]
fn old_values_are_cinematic_and_changed_ones_are_none() {
    let old = json!({
        "zoomInDurationMs": 1522.575, "zoomOutDurationMs": 1015.05, "cursorSize": 2.5, "cursorSmoothing": 0.67,
        "cursorSpringStiffnessMultiplier": 0.92, "cursorSpringDampingMultiplier": 1.36,
        "cursorSpringMassMultiplier": 1.29, "cursorClickBounce": 2, "cursorClickBounceDuration": 350
    });
    let mut editor = Editor::from_value(&old);
    assert_eq!(editor.motion_preset(), Some(MotionPreset::Cinematic));
    editor.cursor.cursor_smoothing = 0.5;
    assert_eq!(editor.motion_preset(), None);
    // The same for a new preset
    editor.apply_motion(MotionPreset::Focused);
    editor.zoom_motion.zoom_out_duration_ms += 10.0;
    assert_eq!(editor.motion_preset(), None);
}

/// A project with a look and with things that belong to its recording.
fn project(padding: f64, shape: WebcamShape, ranges: Option<Vec<TimeRange>>, file: &str) -> Editor {
    let mut editor = Editor::default();
    // Linked sides are always equal, so these are not linked
    editor.frame.padding.linked = false;
    editor.frame.padding.top = padding;
    editor.cursor.cursor_size = padding / 10.0;
    editor.caption_settings.font_size = padding + 20.0;
    editor.webcam.shape = shape;
    editor.webcam.visible_ranges = ranges;
    editor.webcam.source_path = Some(file.to_owned());
    editor.clips = vec![Clip {
        id: file.to_owned(),
        end_ms: 1000,
        ..Clip::default()
    }];
    editor.zooms = vec![ZoomRegion {
        id: file.to_owned(),
        end_ms: 500,
        ..ZoomRegion::default()
    }];
    editor
}

/// U-U30-1: a saved look holds nothing of its recording. Covers: [F-RL-LK-12]
#[test]
fn a_style_preset_holds_only_the_look() {
    let ranges = Some(vec![TimeRange {
        start_ms: 0,
        end_ms: 500,
    }]);
    let editor = project(40.0, WebcamShape::Circle, ranges, "a.mkv");
    let mut presets = StylePresets::default();
    assert!(presets.save(" Mine ", &editor));
    assert!(!presets.save("  ", &editor), "no name");
    let text = presets.to_json();
    // Neither the regions nor the ranges nor the file
    for gone in [
        "Regions",
        "visibleRanges",
        "sourcePath",
        "timeOffsetMs",
        "a.mkv",
        "autoCaptions\"",
    ] {
        assert!(!text.contains(gone), "{gone}");
    }
    // The part of the screen that is shown belongs to the recording too
    assert!(!presets.get("Mine").unwrap().look.contains_key("cropRegion"));
    // The file brings the same back; the same name is replaced
    let mut read = StylePresets::from_json(&text);
    assert_eq!(read, presets);
    read.save("Mine", &project(60.0, WebcamShape::Circle, None, "a.mkv"));
    assert_eq!(read.names().collect::<Vec<_>>(), ["Mine"]);
    assert!(read != presets && read.delete("Mine") && !read.delete("Mine"));
    // A damaged entry does not take the others with it
    let half = format!("[{{\"name\": 5}}, {}]", text.trim().trim_matches(['[', ']']));
    assert_eq!(StylePresets::from_json(&half), presets);
}

/// U-U30-2: the look goes over, the regions, the camera file and the times with a camera picture stay. Covers: [F-RL-LK-12]
#[test]
fn a_look_leaves_the_recording_of_the_other_project_alone() {
    // Two projects that differ in everything
    let ranges = |end_ms| Some(vec![TimeRange { start_ms: 0, end_ms }]);
    let from = project(40.0, WebcamShape::Circle, ranges(500), "a.mkv");
    let mut to = project(8.0, WebcamShape::Rectangle, ranges(700), "b.mkv");
    let before = to.clone();
    to.apply_look(&from.look());
    assert_eq!(
        (to.frame.padding, to.cursor.cursor_size),
        (from.frame.padding, 4.0)
    );
    assert_eq!(
        (to.webcam.shape, to.caption_settings.font_size),
        (WebcamShape::Circle, 60.0)
    );
    assert_eq!(to.webcam.visible_ranges, ranges(700));
    assert_eq!(to.webcam.source_path, before.webcam.source_path);
    assert_eq!((&to.clips, &to.zooms), (&before.clips, &before.zooms));
    // A preset file that names ranges does not bring them either
    let mut forged: Map<String, Value> = from.look();
    forged.insert("webcam".into(), json!({ "visibleRanges": [], "mirror": true }));
    to.apply_look(&forged);
    assert_eq!(to.webcam.visible_ranges, ranges(700));
}

/// U-U31-3 and the settings per clip: a clip's own, then those for all clips, then as recorded; separating makes the clip silent and
/// puts its sound under it. Covers: [F-RL-LK-14]
#[test]
fn a_clip_has_its_own_sound_and_can_be_separated_from_it() {
    let clip = |id: &str, start_ms: i64| Clip {
        id: id.into(),
        start_ms,
        end_ms: start_ms + 1000,
        ..Clip::default()
    };
    let mut editor = Editor {
        clips: vec![clip("a", 0), clip("b", 1000)],
        ..Editor::default()
    };
    let level = |volume| SourceAudio {
        volume,
        normalize: false,
    };
    assert!(editor.set_source_audio(None, "mic", level(0.5)));
    assert!(editor.set_source_audio(Some("b"), "mic", level(7.0)));
    assert!(!editor.set_source_audio(Some("gone"), "mic", level(1.0)));
    let volumes = |id: &str| ["system", "mic"].map(|track| editor.source_audio(id, track).volume);
    // More than full is not offered
    assert_eq!((volumes("a"), volumes("b")), ([1.0, 0.5], [1.0, 1.0]));

    let sound = editor.separate_audio("b", "/m/b.m4a", 2000).unwrap();
    assert_eq!(
        [&editor.clips[0], &editor.clips[1]].map(|c| c.muted),
        [false, true]
    );
    let region = &editor.audio[0];
    assert_eq!(
        (region.id == sound, region.audio_path.as_str()),
        (true, "/m/b.m4a")
    );
    assert_eq!((region.start_ms, region.end_ms), (1000, 2000));
    // Without the clip nothing happens
    assert!(editor.separate_audio("gone", "/m/x.m4a", 2000).is_err());
    assert_eq!(editor.audio.len(), 1);
}
