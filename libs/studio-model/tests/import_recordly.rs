//! One-way import of a Recordly project (plan v8 U-45). The fixtures are written by hand from the fields of the spec.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use serde_json::{Value, json};
use sx_studio_model::{Clip, CursorStyle, Editor, Project, ProjectError};

fn fixture(name: &str) -> String {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/studio/");
    std::fs::read_to_string(format!("{folder}{name}")).unwrap()
}

fn import(editor: &Value) -> Editor {
    let text = json!({ "version": 2, "videoPath": "a.mp4", "editor": editor }).to_string();
    Project::from_recordly(&text).unwrap().editor
}

/// Every value `wanted` names is in `found`; numbers are compared as numbers.
fn check_holds(wanted: &Value, found: &Value, at: &str) {
    // Objects and lists go on inside
    match (wanted, found) {
        (Value::Object(wanted), Value::Object(found)) => {
            // Each key the fixture names
            for (key, value) in wanted {
                check_holds(
                    value,
                    found.get(key).unwrap_or(&Value::Null),
                    &format!("{at}.{key}"),
                );
            }
        }
        (Value::Array(wanted), Value::Array(found)) => {
            assert_eq!(wanted.len(), found.len(), "{at}");
            // Item by item
            for (index, (wanted, found)) in wanted.iter().zip(found).enumerate() {
                check_holds(wanted, found, &format!("{at}[{index}]"));
            }
        }
        (Value::Number(wanted), found) => assert_eq!(wanted.as_f64(), found.as_f64(), "{at}"),
        _ => assert_eq!(wanted, found, "{at}"),
    }
}

/// U-U45-1: every edit arrives; paths lose their `file://`, the old webcam fields and the cursor get their names here, and the undo
/// steps stay behind. Covers: [F-RL-AP-10]
#[test]
fn a_recordly_project_becomes_one_of_ours() {
    let project = Project::from_recordly(&fixture("project-v2.recordly")).unwrap();
    // Steps of another app cannot be undone here
    assert_eq!(project.history, None);
    let found: Value = serde_json::from_str(&project.to_json().unwrap()).unwrap();
    let wanted: Value = serde_json::from_str(&fixture("project-v2-imported.sxstudio")).unwrap();
    check_holds(&wanted, &found, "");
}

/// U-U45-2: a project from before the clips says what was removed; the rest becomes the clips. Covers: [F-RL-AP-10]
#[test]
fn removed_parts_become_clips() {
    let trims = json!({ "trimRegions": [
        { "id": "trim-2", "startMs": 6000, "endMs": 8000 },
        { "id": "trim-1", "startMs": 0, "endMs": 1000 },
    ] });
    let mut editor = import(&trims);
    // As when the recording opens
    editor.bind_footage(10_000);
    let footage = |clip: &Clip| (clip.source_start_ms.unwrap(), clip.source_end());
    let kept: Vec<_> = editor.clips.iter().map(footage).collect();
    assert_eq!(kept, [(1000, 6000), (8000, 10_000)]);
}

/// What this app does not have gets the default here: the pictures that come with Recordly, its other cursors.
/// Covers: [F-RL-AP-10]
#[test]
fn what_only_recordly_has_gets_the_default() {
    let usual = Editor::default();
    // Its own pictures and the picture of the desktop of that moment
    for wallpaper in [
        "/wallpapers/tahoe-light.jpg",
        "wallpapers/levels.jpg",
        "desktop-wallpaper",
    ] {
        let editor = import(&json!({ "wallpaper": wallpaper, "cursorStyle": "bee" }));
        assert_eq!(editor.frame.wallpaper, usual.frame.wallpaper, "{wallpaper}");
        assert_eq!(editor.cursor.cursor_style, CursorStyle::Default);
    }
    // A colour is one here too
    assert_eq!(
        import(&json!({ "wallpaper": "#112233" })).frame.wallpaper,
        "#112233"
    );
    // The name of the light cursor in older files
    assert_eq!(
        import(&json!({ "cursorStyle": "mono" })).cursor.cursor_style,
        CursorStyle::Inverted
    );
}

/// An empty or damaged editor is no reason to refuse; no video and no JSON are. Covers: [F-RL-AP-10]
#[test]
fn only_a_file_without_a_recording_is_refused() {
    let bare =
        Project::from_recordly(r#"{ "videoPath": "file:///C:/My%20Videos/a.mp4", "editor": 5 }"#).unwrap();
    // Still a project
    assert_eq!(bare.editor, Editor::default());
    assert_eq!(bare.video_path, "C:/My Videos/a.mp4");
    assert!(matches!(Project::from_recordly("{}"), Err(ProjectError::NoVideo)));
    assert!(matches!(Project::from_recordly("no"), Err(ProjectError::Json(_))));
}
