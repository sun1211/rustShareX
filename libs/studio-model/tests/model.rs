//! The project model against `Recordly-analysis.md` §5 and plan v8 K-03.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use sx_studio_model::{
    CaptureSourceKind, Clip, CursorStyle, Editor, Padding, Project, SessionManifest, clips_to_trims,
    source_to_timeline, timeline_to_source, trims_to_clips,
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

fn editor(json: &str) -> Editor {
    Editor::from_value(&serde_json::from_str(json).unwrap())
}

/// U-K03-1. Covers: [F-RL-AP-01]
#[test]
fn an_empty_project_has_every_default() {
    let read = editor("{}");
    assert_eq!(read, Editor::default());
    // The numbers of the spec, not only "equal to itself"
    assert_eq!(read.frame.shadow_intensity, 0.5);
    assert_eq!(read.frame.padding, Padding::all(0.0));
    assert_eq!(read.frame.aspect_ratio, "native");
    assert_eq!(
        (
            read.zoom_motion.zoom_in_duration_ms,
            read.zoom_motion.zoom_out_duration_ms
        ),
        (1522.575, 1015.05)
    );
    assert_eq!(
        (
            read.cursor.cursor_size,
            read.cursor.cursor_smoothing,
            read.cursor.cursor_sway
        ),
        (3.0, 0.67, 0.4)
    );
    assert_eq!(
        (read.webcam.width, read.webcam.margin, read.webcam.enabled),
        (50.0, 24.0, false)
    );
    assert_eq!(
        (read.caption_settings.font_size, read.caption_settings.max_width),
        (30.0, 62.0)
    );
}

/// U-K03-2. Covers: [F-RL-AP-01]
#[test]
fn a_bad_value_costs_only_its_own_field() {
    let read = editor(
        r##"{"cursorStyle":"nope","cursorSize":7,"cursorSmoothing":"x","borderRadius":999,"aspectRatio":"1:30",
            "padding":{"top":-5,"bottom":300,"left":7,"linked":false},"webcam":{"shape":3,"margin":40}}"##,
    );
    assert_eq!(read.cursor.cursor_style, CursorStyle::Default);
    assert_eq!(
        (read.cursor.cursor_size, read.cursor.cursor_smoothing),
        (7.0, 0.67)
    );
    // Numbers out of range are clamped, a ratio beyond 1:20 falls back
    assert_eq!(read.frame.border_radius, 50.0);
    assert_eq!(read.frame.aspect_ratio, "native");
    let padding = read.frame.padding;
    assert_eq!(
        (padding.top, padding.bottom, padding.left, padding.right),
        (0.0, 250.0, 7.0, 0.0)
    );
    assert_eq!(read.webcam.margin, 40.0);
}

/// U-K03-3. Covers: [F-RL-TL-02]
#[test]
fn time_inside_a_clip_follows_its_source_and_speed() {
    let clips = [clip("a", 0, 1000, 2000, 2.0)];
    assert_eq!(timeline_to_source(500, &clips), 3000);
    assert_eq!(source_to_timeline(3000, &clips), 500);
}

/// U-K03-4. Covers: [F-RL-TL-02]
#[test]
fn time_outside_every_clip_is_the_nearest_edge() {
    let clips = [clip("a", 0, 1000, 2000, 2.0), clip("b", 1000, 2000, 8000, 1.0)];
    assert_eq!(timeline_to_source(5000, &clips), 9000);
    // 4100 is cut away: the end of clip a (4000) is nearer than the start of clip b (8000)
    assert_eq!(source_to_timeline(4100, &clips), 1000);
    assert_eq!(source_to_timeline(0, &clips), 0);
    assert_eq!(timeline_to_source(1234, &[]), 1234);
}

/// U-K03-5. Covers: [F-RL-TL-02]
#[test]
fn a_speed_that_is_not_positive_counts_as_one() {
    // Every speed that cannot be played
    for speed in [0.0, -2.0, f64::NAN, f64::INFINITY] {
        assert_eq!(
            timeline_to_source(500, &[clip("a", 0, 1000, 2000, speed)]),
            2500,
            "speed {speed}"
        );
    }
}

/// U-K03-6. Covers: [F-RL-TL-02]
#[test]
fn trims_and_clips_are_each_others_complement() {
    let clips = [clip("a", 0, 2000, 1000, 1.0), clip("b", 2000, 3000, 6000, 2.0)];
    // What the clips do not show, in recording time
    let trims = clips_to_trims(&clips, 10_000);
    let spans: Vec<_> = trims.iter().map(|trim| (trim.start_ms, trim.end_ms)).collect();
    assert_eq!(spans, [(0, 1000), (3000, 6000), (8000, 10_000)]);
    let back = trims_to_clips(&trims, 10_000);
    let spans: Vec<_> = back.iter().map(|clip| (clip.start_ms, clip.end_ms)).collect();
    assert_eq!(spans, [(1000, 3000), (6000, 8000)]);
    assert_eq!(clips_to_trims(&back, 10_000), trims);
}

/// U-K03-7. Covers: [F-RL-TL-02]
#[test]
fn an_old_project_with_gaps_is_packed_and_keeps_its_footage() {
    let project = Project::from_json(&fixture("project-gaps-legacy.json")).unwrap();
    let clips = &project.editor.clips;
    let spans: Vec<_> = clips.iter().map(|clip| (clip.start_ms, clip.end_ms)).collect();
    assert_eq!(spans, [(0, 2000), (2000, 4000), (4000, 5000)]);
    // Moved clips still show the same footage
    let sources: Vec<_> = clips
        .iter()
        .map(|clip| (clip.source_start(), clip.source_end()))
        .collect();
    assert_eq!(sources, [(0, 2000), (3000, 5000), (7000, 9000)]);
}

/// U-K03-8. Covers: [F-RL-REC-05]
#[test]
fn a_window_recording_starts_with_space_around_it() {
    let session = SessionManifest::from_json(&fixture("session.recordly-like.json")).unwrap();
    assert_eq!(
        session.webcam_file_name.as_deref(),
        Some("webcam-320x240-10s.mkv")
    );
    assert_eq!(
        (session.time_offset_ms, session.capture_source_kind),
        (120, CaptureSourceKind::Window)
    );
    assert_eq!(session.capture_source_kind.default_padding(), Padding::all(25.0));
    assert_eq!(CaptureSourceKind::Screen.default_padding(), Padding::all(0.0));
    assert_eq!(SessionManifest::from_json(&session.to_json()), Some(session));
    // Version 1 is accepted, a later one and a manifest without a video are not
    assert!(SessionManifest::from_json(r#"{"version":1,"videoFileName":"a.mkv"}"#).is_some());
    assert!(SessionManifest::from_json(r#"{"version":3,"videoFileName":"a.mkv"}"#).is_none());
    assert!(SessionManifest::from_json(r#"{"version":2}"#).is_none());
}

/// Covers: [F-RL-AP-01]
#[test]
fn a_project_survives_writing_and_reading() {
    let project = Project::from_json(&fixture("project-v1.sxstudio")).unwrap();
    // The fixture's own values arrive
    assert_eq!(project.editor.clips.len(), 2);
    assert_eq!(project.editor.frame.padding, Padding::all(10.0));
    assert_eq!(
        project.editor.captions.first().map(|cue| cue.words.len()),
        Some(2)
    );
    assert_eq!(Project::from_json(&project.to_json().unwrap()).unwrap(), project);
}

/// Covers: [F-RL-AP-01]
#[test]
fn only_text_without_a_recording_is_refused() {
    assert!(Project::from_json("not json").is_err());
    assert!(Project::from_json(r#"{"version":1,"editor":{}}"#).is_err());
    assert!(Project::from_json(r#"{"videoPath":"a.mkv","editor":7}"#).is_ok());
}
