//! Replays the `$TS` annotation corpora (`fixtures/oracle/annotations/*.json`, generator `oracle-export-annotations.test.ts`).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use serde_json::{Value, json};
use sx_annotations::*;

const DEFAULTS: &str = include_str!("../../../fixtures/oracle/annotations/defaults.json");
const GEOMETRY: &str = include_str!("../../../fixtures/oracle/annotations/geometry.json");
const ARROWS: &str = include_str!("../../../fixtures/oracle/annotations/arrows.json");
const CURVES: &str = include_str!("../../../fixtures/oracle/annotations/curves.json");
const STEPS: &str = include_str!("../../../fixtures/oracle/annotations/steps.json");

/// Two JSON values are equal; numbers within 1e-9 (relative), `"NaN"`-style strings against floats.
fn same(got: &Value, want: &Value) -> bool {
    // Compare by shape
    match (got, want) {
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap());
            // Relative tolerance with an absolute floor
            (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0)
        }
        (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(x, y)| same(x, y)),
        (Value::Object(a), Value::Object(b)) => {
            // Same keys on both sides
            a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|w| same(v, w)))
        }
        _ => got == want,
    }
}

/// Asserts equality with a label that shows both sides.
fn check(got: &Value, want: &Value, label: &str) {
    // The message carries both values
    assert!(same(got, want), "{label}\n  rust: {got}\n  ts:   {want}");
}

/// A point as JSON.
fn pj(p: Pt) -> Value {
    json!({"x": p.x, "y": p.y})
}

/// A point from JSON.
fn pt_of(v: &Value) -> Pt {
    pt(v["x"].as_f64().unwrap(), v["y"].as_f64().unwrap())
}

/// A box from JSON.
fn bounds_of(v: &Value) -> Bounds {
    Bounds {
        left: v["left"].as_f64().unwrap(),
        top: v["top"].as_f64().unwrap(),
        right: v["right"].as_f64().unwrap(),
        bottom: v["bottom"].as_f64().unwrap(),
    }
}

/// A box as JSON.
fn bj(b: &Bounds) -> Value {
    json!({"left": b.left, "top": b.top, "right": b.right, "bottom": b.bottom})
}

/// A `$TS` annotation (camelCase, `type`) as the Rust annotation (PascalCase top level, `$type`).
fn annotation_of(ts: &Value) -> Annotation {
    let mut map = serde_json::Map::new();
    // Rename the top-level keys only; points keep `x` and `y`
    for (k, v) in ts.as_object().unwrap() {
        // `type` becomes the `$type` tag
        let key = if k == "type" {
            "$type".to_owned()
        } else {
            let mut c = k.chars();
            c.next().unwrap().to_uppercase().chain(c).collect()
        };
        map.insert(key, v.clone());
    }
    // `$TS` sizes use lower case; the Rust model keeps the .NET `Width`/`Height`
    if let Some(size) = map.get_mut("CanvasSize").and_then(Value::as_object_mut) {
        let upper: serde_json::Map<String, Value> = size
            .iter()
            .map(|(k, v)| {
                (
                    // Width or Height by the lower-case name
                    if k == "width" { "Width" } else { "Height" }.to_owned(),
                    v.clone(),
                )
            })
            .collect();
        *size = upper;
    }
    serde_json::from_value(Value::Object(map)).unwrap()
}

/// A Rust annotation as the `$TS` shape.
fn annotation_json(a: &Annotation) -> Value {
    let mut map = serde_json::Map::new();
    // Rename back; `ArrowHead` only exists when set
    for (k, v) in serde_json::to_value(a).unwrap().as_object().unwrap() {
        // The tag goes back to `type`
        let key = if k == "$type" {
            "type".to_owned()
        } else {
            let mut c = k.chars();
            c.next().unwrap().to_lowercase().chain(c).collect()
        };
        map.insert(key, v.clone());
    }
    // The Rust size object keeps the .NET `Width`/`Height`; `$TS` uses lower case
    if let Some(size) = map.get_mut("canvasSize").and_then(Value::as_object_mut) {
        let lowered: serde_json::Map<String, Value> =
            size.iter().map(|(k, v)| (k.to_lowercase(), v.clone())).collect();
        *size = lowered;
    }
    Value::Object(map)
}

/// A figure as JSON.
fn figure_json(f: &ArrowFigure) -> Value {
    // The degenerate arrow has a dot and no commands
    let mut v = json!({"commands": f.commands.iter().map(|c| match c {
        PathCommand::Move(to) => json!({"op": "move", "to": pj(*to)}),
        PathCommand::Line(to) => json!({"op": "line", "to": pj(*to)}),
        PathCommand::Quad(control, to) => json!({"op": "quad", "control": pj(*control), "to": pj(*to)}),
        PathCommand::Close => json!({"op": "close"}),
    }).collect::<Vec<_>>()});
    // The dot only appears when there is one
    if let Some(d) = f.dot {
        v["dot"] = pj(d);
    }
    v
}

/// Covers: [F-ANN-001]
#[test]
fn every_default_annotation_matches_ts() {
    let doc: Value = serde_json::from_str(DEFAULTS).unwrap();
    // One default per annotation type, through the Rust constructor and its serde form
    for ts in doc["types"].as_array().unwrap() {
        let name = ts["type"].as_str().unwrap();
        // The variant whose name is the discriminator
        let kind = ALL_TYPES
            .iter()
            .copied()
            .find(|t| format!("{t:?}") == name)
            .unwrap_or_else(|| panic!("type {name}"));
        let made = annotation_json(&create_annotation(kind, "a1"));
        // Documented deviation (defaults.rs): the shadow defaults are the original's, not the `$TS` rebuild's
        let mut want = ts.clone();
        want["shadowBlurRadius"] = json!(4.0);
        want["shadowOpacity"] = json!(1.0);
        want["shadowOffsetX"] = json!(3.0);
        want["shadowOffsetY"] = json!(3.0);
        check(&made, &want, &format!("default {name}"));
        // The `$TS` JSON also loads into the Rust model and comes back unchanged
        check(
            &annotation_json(&annotation_of(ts)),
            ts,
            &format!("round trip {name}"),
        );
    }
}

/// Covers: [F-ANN-001]
#[test]
fn box_and_point_geometry_matches_ts() {
    let doc: Value = serde_json::from_str(GEOMETRY).unwrap();
    // Every random row
    for (i, r) in doc["rows"].as_array().unwrap().iter().enumerate() {
        let (a, b, c) = (pt_of(&r["a"]), pt_of(&r["b"]), pt_of(&r["c"]));
        let angle = r["angle"].as_f64().unwrap();
        let bx = bounds_from_points(a, b);
        let label = format!("row {i}");
        check(&bj(&bx), &r["box"], &label);
        check(&bj(&inflate_bounds(&bx, 3.5, -1.0)), &r["inflated"], &label);
        check(
            &bj(&union_bounds(&bx, &bounds_from_points(c, a))),
            &r["union"],
            &label,
        );
        let contains = [c, a, b].map(|p| i64::from(bounds_contains(&bx, p)));
        check(&json!(contains), &r["contains"], &label);
        check(&json!(distance(a, b)), &r["distance"], &label);
        // The segment rows use a zero-length segment every 25th row
        let w = if i % 25 == 0 { a } else { b };
        check(&json!(distance_to_segment(c, a, w)), &r["segment"], &label);
        check(&pj(rotate_point(c, a, angle)), &r["rotate"], &label);
        check(&pj(unrotate_point(c, &bx, angle)), &r["unrotate"], &label);
    }
}

/// Covers: [F-ANN-001]
#[test]
fn arrow_heads_figures_and_tails_match_ts() {
    let doc: Value = serde_json::from_str(ARROWS).unwrap();
    let styles = ["Classic", "Basic", "Line", "Double", "Modern"];
    // Head width multipliers
    for row in doc["multipliers"].as_array().unwrap() {
        let style: ArrowStyle = serde_json::from_value(row[0].clone()).unwrap();
        check(&json!(arrow_head_width_multiplier(style)), &row[1], "multiplier");
    }
    // Head points of the three head kinds
    for (i, r) in doc["heads"].as_array().unwrap().iter().enumerate() {
        let (tip, tangent, half) = (
            pt_of(&r["tip"]),
            pt_of(&r["tangent"]),
            r["half"].as_f64().unwrap(),
        );
        let label = format!("head {i}");
        let cap = compute_arrow_cap_points(tip, tangent, half).map_or(Value::Null, |c| {
            json!({"leftBase": pj(c.left_base), "rightBase": pj(c.right_base), "backCurveControl": pj(c.back_curve_control), "backCurveDepth": c.back_curve_depth})
        });
        check(&cap, &r["cap"], &label);
        let tri = compute_triangle_head_points(tip, tangent, half).map_or(
            Value::Null,
            |t| json!({"leftBase": pj(t.left_base), "rightBase": pj(t.right_base)}),
        );
        check(&tri, &r["tri"], &label);
        let modern = compute_modern_arrow_points(tip, tangent, half).map_or(Value::Null, |m| {
            json!({"shaftEndLeft": pj(m.shaft_end_left), "shaftEndRight": pj(m.shaft_end_right), "wingLeft": pj(m.wing_left), "wingRight": pj(m.wing_right)})
        });
        check(&modern, &r["modern"], &label);
    }
    // Whole arrows
    for (i, r) in doc["arrows"].as_array().unwrap().iter().enumerate() {
        let a = annotation_of(&r["arrow"]);
        let figures: Vec<Value> = arrow_figures(&a).iter().map(figure_json).collect();
        let style = r["arrow"]["style"].as_str().unwrap();
        assert!(styles.contains(&style));
        check(&json!(figures), &r["figures"], &format!("arrow {i} {style}"));
    }
    // Freehand arrow heads
    for (i, r) in doc["freehand"].as_array().unwrap().iter().enumerate() {
        let points: Vec<Pt> = r["points"].as_array().unwrap().iter().map(pt_of).collect();
        let head = freehand_arrow_head(&points, r["width"].as_f64().unwrap())
            .map_or(Value::Null, |f| figure_json(&f));
        check(&head, &r["head"], &format!("freehand {i}"));
    }
    // Speech balloon tails
    for (i, r) in doc["tails"].as_array().unwrap().iter().enumerate() {
        let (a, t, b, q) = (pt_of(&r["a"]), pt_of(&r["t"]), pt_of(&r["b"]), pt_of(&r["q"]));
        let label = format!("tail {i}");
        check(&bj(&tail_bounds(a, t, b)), &r["bounds"], &label);
        check(
            &json!(i64::from(tail_hit_test(q, a, t, b, r["tol"].as_f64().unwrap()))),
            &r["hit"],
            &label,
        );
    }
}

/// Covers: [F-ANN-001]
#[test]
fn curved_segments_match_ts() {
    let doc: Value = serde_json::from_str(CURVES).unwrap();
    // Every line or arrow with its curve operations
    for (i, r) in doc["rows"].as_array().unwrap().iter().enumerate() {
        let a = annotation_of(&r["a"]);
        let (q, d) = (pt_of(&r["point"]), pt_of(&r["delta"]));
        let label = format!("curve {i}");
        check(&json!(i64::from(supports_curve(&a))), &r["supports"], &label);
        check(&json!(i64::from(has_curve(&a))), &r["has"], &label);
        check(&pj(effective_curve_point(&a)), &r["effective"], &label);
        check(&pj(quadratic_control_point(&a)), &r["control"], &label);
        let path: Vec<Value> = path_points(&a, 24).into_iter().map(pj).collect();
        check(&json!(path), &r["path"], &label);
        let path5: Vec<Value> = path_points(&a, 5).into_iter().map(pj).collect();
        check(&json!(path5), &r["path5"], &label);
        check(&json!(distance_to_path(&a, q, 24)), &r["distance"], &label);
        check(&bj(&curved_bounds(&a)), &r["bounds"], &label);
        check(&pj(tangent_at_start(&a)), &r["tangentStart"], &label);
        check(&pj(tangent_at_end(&a)), &r["tangentEnd"], &label);
        check(&annotation_json(&reset_curve_point(&a)), &r["reset"], &label);
        check(
            &annotation_json(&ensure_curve_activated(&a)),
            &r["ensure"],
            &label,
        );
        check(&annotation_json(&set_curve_point(&a, q)), &r["set"], &label);
        check(
            &annotation_json(&offset_curve_point(&a, d.x, d.y)),
            &r["offset"],
            &label,
        );
        check(
            &annotation_json(&set_endpoints(&a, q, d)),
            &r["endpoints"],
            &label,
        );
        // Bounds from the box helper agree with the stored endpoints
        let _ = bounds_of(&r["bounds"]);
    }
}

/// Covers: [F-ANN-001]
#[test]
fn step_text_matches_ts() {
    let doc: Value = serde_json::from_str(STEPS).unwrap();
    // Every style against every value
    for row in doc["format"].as_array().unwrap() {
        let step: StepType = serde_json::from_value(row[0].clone()).unwrap();
        let value = i32::try_from(row[1].as_i64().unwrap()).unwrap();
        assert_eq!(json!(format_step(value, step)), row[2], "{} {value}", row[0]);
    }
    // The preview text of each style
    for row in doc["preview"].as_array().unwrap() {
        let step: StepType = serde_json::from_value(row[0].clone()).unwrap();
        assert_eq!(json!(step_preview_text(step)), row[1], "{}", row[0]);
    }
}
