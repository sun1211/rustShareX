//! The control tables, the crop rules and the Add menu without a window (plan v8 U-34).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use sx_feature_studio::STUDIO_EN;
use sx_feature_studio::controls::{
    ANNOTATION, CURSOR, Control, ControlKind, MOTION, Need, SCENE, WEBCAM, get_patch, is_ratio,
};
use sx_feature_studio::crop_model::{Handle, drag, to_pixels, with_pixel, with_ratio};
use sx_feature_studio::edit::{EditOp, Recording, apply};
use sx_studio_model::{AnnotationKind, Crop, Editor};

const SIZE: (u32, u32) = (1280, 720);

/// A value of the control that is not `now`.
fn other(control: &Control, now: &Value) -> Value {
    // Something else than what is stored
    match control.kind {
        ControlKind::Slider(min, max, ..) => json!(if now.as_f64() == Some(max) { min } else { max }),
        ControlKind::Switch => json!(!now.as_bool().unwrap()),
        ControlKind::Choice(choices) => {
            let mut names = choices.iter().map(|(name, _)| json!(name));
            names.find(|name| name != now).unwrap()
        }
        ControlKind::Color => json!("#123456"),
    }
}

/// The places where two values differ.
fn differences(a: &Value, b: &Value, path: &str, out: &mut BTreeSet<String>) {
    // Objects are compared by their keys
    match (a.as_object(), b.as_object()) {
        (Some(left), Some(right)) => {
            let keys: BTreeSet<&String> = left.keys().chain(right.keys()).collect();
            // Every key of either side
            for key in keys {
                // The path of the outermost level has no slash
                let path = if path.is_empty() {
                    key.clone()
                } else {
                    format!("{path}/{key}")
                };
                let of = |map: &serde_json::Map<String, Value>| map.get(key).cloned().unwrap_or(Value::Null);
                differences(&of(left), &of(right), &path, out);
            }
        }
        _ if a != b => {
            out.insert(path.to_owned());
        }
        _ => {}
    }
}

fn run(editor: &mut Editor, op: EditOp) -> Option<String> {
    let recording = Recording {
        duration_ms: 10_000,
        samples: &[],
    };
    apply(editor, op, &recording).unwrap()
}

/// What has to be stored before the control is there.
fn met(need: Need) -> Option<Map<String, Value>> {
    // Names are needed only by annotations, whose kind is fixed, by the effects and by the webcam's own place
    match need {
        Need::Always => None,
        Need::On(path) => Some(get_patch(path, json!(true))),
        Need::Off(path) => Some(get_patch(path, json!(false))),
        Need::Is(path, wanted) => Some(get_patch(path, json!(wanted))),
        Need::Not(path, _) => Some(get_patch(path, json!("echo"))),
    }
}

/// E-U34-1 for every control: it exists in the stored project, and changing it changes that one value.
/// Covers: [F-RL-LK-01][F-RL-LK-04][F-RL-LK-10][F-RL-LK-12]
#[test]
fn every_control_changes_one_stored_value() {
    // The four tools with a table
    for control in [SCENE, CURSOR, WEBCAM, MOTION].concat() {
        let mut editor = Editor::default();
        // Bring the control onto the panel first
        if let Some(values) = met(control.need) {
            run(&mut editor, EditOp::SetLook { values });
        }
        let before = serde_json::to_value(&editor).unwrap();
        assert!(control.is_shown(&before, true), "{} is not shown", control.id);
        let now = control.value(&before).expect(control.path);
        let values = get_patch(control.path, other(&control, now));
        run(&mut editor, EditOp::SetLook { values });
        let after = serde_json::to_value(&editor).unwrap();
        let mut found = BTreeSet::new();
        differences(&before, &after, "", &mut found);
        // Linked sides follow the top one
        let wanted = if control.id == "s-stu-13-padding" {
            ["top", "bottom", "left", "right"]
                .map(|side| format!("padding/{side}"))
                .into()
        } else {
            BTreeSet::from([control.path.to_owned()])
        };
        assert_eq!(found, wanted, "{}", control.id);
    }
}

/// E-U34-1, the other half: what the user reads on a control is what it stores, by the names of the project file
/// (`Recordly-analysis.md` §6). Covers: [F-RL-LK-01][F-RL-LK-04][F-RL-LK-10][F-RL-LK-12]
#[test]
fn a_control_stores_what_its_name_says() {
    // Tool, name on the screen, field
    for (tool, name, field) in [
        (SCENE, "Corner radius", "borderRadius"),
        (SCENE, "Shadow", "shadowIntensity"),
        (SCENE, "Background blur", "backgroundBlur"),
        (CURSOR, "Size", "cursorSize"),
        (CURSOR, "Smoothing", "cursorSmoothing"),
        (CURSOR, "Sway", "cursorSway"),
        (CURSOR, "Shrink on a click", "cursorClickBounce"),
        (CURSOR, "Effect size", "cursorClickEffectScale"),
        (WEBCAM, "Roundness", "webcam/roundness"),
        (WEBCAM, "Distance to the edge", "webcam/margin"),
        (WEBCAM, "Shrink while zooming", "webcam/reactToZoom"),
        (MOTION, "Time to zoom in", "zoomInDurationMs"),
        (MOTION, "Time to zoom out", "zoomOutDurationMs"),
        (MOTION, "Motion blur", "zoomMotionBlur"),
    ] {
        let named = tool
            .iter()
            .find(|control| STUDIO_EN.contains(&format!("\n{} = {name}\n", control.text)));
        assert_eq!(named.expect(name).path, field, "{name}");
    }
}

/// The same for the kinds of annotation with controls. Covers: [F-RL-LK-12]
#[test]
fn every_annotation_control_changes_one_stored_value() {
    // Each control belongs to one kind or to all
    for control in ANNOTATION {
        // The kind that has this control
        let kind = match control.need {
            Need::Is(_, "figure") => AnnotationKind::Figure,
            Need::Is(_, "blur") => AnnotationKind::Blur,
            Need::Always | Need::On(_) | Need::Off(_) | Need::Is(..) | Need::Not(..) => AnnotationKind::Text,
        };
        let mut editor = Editor::default();
        let content = "words".to_owned();
        let id = run(&mut editor, EditOp::AddAnnotation { kind, content, at: 0 }).unwrap();
        let before = serde_json::to_value(&editor.annotations[0]).unwrap();
        assert!(control.is_shown(&before, false), "{}", control.id);
        // One change, compared with everything the annotation stores
        let now = control.value(&before).expect(control.path);
        let values = get_patch(control.path, other(control, now));
        run(&mut editor, EditOp::SetAnnotation { id, values });
        let after = serde_json::to_value(&editor.annotations[0]).unwrap();
        let mut found = BTreeSet::new();
        differences(&before, &after, "", &mut found);
        assert_eq!(found, BTreeSet::from([control.path.to_owned()]), "{}", control.id);
    }
}

/// Every name in the tables has a text, and no test id is used twice. Covers: [F-RL-AP-07]
#[test]
fn every_control_has_a_name_and_an_id_of_its_own() {
    let all = [SCENE, CURSOR, WEBCAM, MOTION, ANNOTATION].concat();
    let ids: BTreeSet<&str> = all.iter().map(|control| control.id).collect();
    assert_eq!(ids.len(), all.len());
    // The name and the names of the choices
    for control in &all {
        // Only choices have names to look for
        let choices = match control.kind {
            ControlKind::Choice(choices) => choices,
            ControlKind::Slider(..) | ControlKind::Switch | ControlKind::Color => &[],
        };
        let mut keys = choices.iter().map(|(_, key)| *key).chain([control.text]);
        assert!(
            keys.all(|key| STUDIO_EN.contains(&format!("\n{key} ="))),
            "{}",
            control.id
        );
    }
}

/// A typed shape of the canvas. Covers: [F-RL-LK-04]
#[test]
fn a_typed_ratio_is_two_numbers_that_are_not_too_far_apart() {
    assert!(is_ratio("21:9") && is_ratio("1:20") && is_ratio(" 3 : 2 "));
    assert!(!is_ratio("") && !is_ratio("16") && !is_ratio("0:9") && !is_ratio("1:21") && !is_ratio("a:b"));
}

fn px(crop: &Crop) -> [i64; 4] {
    to_pixels(crop, SIZE).map(|one| one.round() as i64)
}

/// E-U34-4 and the drag rules of the crop editor. Covers: [F-RL-LK-04]
#[test]
fn the_crop_follows_edges_numbers_and_a_fixed_shape() {
    let all = Crop::default();
    // From the whole picture the right edge stays, there is no room behind it
    let first = with_pixel(&all, 0, 100.0, None, SIZE);
    assert!((first.x - 100.0 / 1280.0).abs() < 1e-9);
    assert_eq!(px(&first), [100, 0, 1180, 720]);
    // With room behind it the size stays
    let small = with_pixel(&all, 2, 800.0, None, SIZE);
    let moved = with_pixel(&small, 0, 100.0, None, SIZE);
    assert!((moved.x - 100.0 / 1280.0).abs() < 1e-9);
    assert_eq!(px(&moved), [100, 0, 800, 720]);
    // The right edge stays while the left one is dragged, also beyond it
    let left = Handle { x: -1, y: 0 };
    assert_eq!(
        px(&drag(&all, left, (200.0, 50.0), None, SIZE)),
        [200, 0, 1080, 720]
    );
    assert_eq!(
        px(&drag(&all, left, (5000.0, 0.0), None, SIZE)),
        [1264, 0, 16, 720]
    );
    // The middle moves without a change of size
    let middle = Handle { x: 0, y: 0 };
    assert_eq!(
        px(&drag(&moved, middle, (900.0, -9.0), None, SIZE)),
        [480, 0, 800, 720]
    );
    // A square from the lower right corner, limited by the height
    let corner = Handle { x: 1, y: 1 };
    assert_eq!(
        px(&drag(&all, corner, (-700.0, -420.0), Some(1.0), SIZE)),
        [0, 0, 580, 580]
    );
    let square = with_ratio(&all, 1.0, SIZE);
    assert_eq!(px(&square), [280, 0, 720, 720]);
    // The shape stays when a number is typed
    assert_eq!(
        px(&with_pixel(&square, 2, 300.0, Some(1.0), SIZE)),
        [280, 0, 300, 300]
    );
    assert_eq!(
        px(&with_pixel(&square, 1, 20.0, Some(1.0), SIZE)),
        [280, 20, 700, 700]
    );
}
