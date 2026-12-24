//! Reading and writing `<video>.cursor.json`.

use crate::TELEMETRY_VERSION;
use crate::sample::{CursorShape, Interaction, Sample, normalize};
use serde::Deserialize;
use serde_json::{Map, Value, json};

/// Why a telemetry file could not be read.
#[derive(Debug, thiserror::Error)]
pub enum TelemetryError {
    /// The text is not JSON.
    #[error("the cursor telemetry is not valid JSON")]
    Json(#[from] serde_json::Error),
}

/// The telemetry file of a video: its whole name plus `.cursor.json`.
pub fn telemetry_path(video_path: &str) -> String {
    format!("{video_path}.cursor.json")
}

/// Reads a file: `{version, samples}` or a bare array of samples. A field of the wrong type is treated as missing, so
/// only text that is not JSON fails.
pub fn from_json(text: &str) -> Result<Vec<Sample>, TelemetryError> {
    let root: Value = serde_json::from_str(text)?;
    // Both forms the spec knows; anything else holds no samples
    let list = root
        .as_array()
        .or_else(|| root.get("samples").and_then(Value::as_array));
    let samples = list
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .map(read_sample)
        .collect();
    Ok(normalize(samples))
}

/// One sample from its object.
fn read_sample(object: &Map<String, Value>) -> Sample {
    let number = |key: &str| object.get(key).and_then(Value::as_f64);
    let text = |key: &str| object.get(key).and_then(Value::as_str);
    Sample {
        time_ms: number("timeMs").unwrap_or(0.0),
        // A missing position is the middle of the captured area
        cx: number("cx").unwrap_or(0.5),
        cy: number("cy").unwrap_or(0.5),
        interaction: text("interactionType").and_then(Interaction::parse),
        mouse_button: object
            .get("mouseButton")
            .and_then(Value::as_u64)
            .and_then(|b| u8::try_from(b).ok()),
        cursor_shape: object
            .get("cursorType")
            .and_then(|v| CursorShape::deserialize(v).ok()),
        cursor_visible: object.get("cursorVisible").and_then(Value::as_bool),
    }
}

/// The text of a version 2 file holding `samples`.
pub fn to_json(samples: &[Sample]) -> String {
    let list: Vec<Value> = samples.iter().map(write_sample).collect();
    json!({ "version": TELEMETRY_VERSION, "samples": list }).to_string()
}

/// One sample as an object; a field without a value is left out.
fn write_sample(sample: &Sample) -> Value {
    let mut object = Map::new();
    object.insert("timeMs".into(), json!(sample.time_ms));
    object.insert("cx".into(), json!(sample.cx));
    object.insert("cy".into(), json!(sample.cy));
    let optional = [
        ("interactionType", sample.interaction.map(|i| json!(i.as_str()))),
        ("mouseButton", sample.mouse_button.map(|b| json!(b))),
        ("cursorType", sample.cursor_shape.map(|s| json!(s))),
        ("cursorVisible", sample.cursor_visible.map(|v| json!(v))),
    ];
    // Missing values are not written as null: readers take a missing key as "unchanged"
    for (key, value) in optional {
        // Only a known value gets a key
        if let Some(value) = value {
            object.insert(key.into(), value);
        }
    }
    Value::Object(object)
}

/// Samples as one JSON object per line: the form of the unfinished file, which only grows at its end.
pub fn to_lines(samples: &[Sample]) -> String {
    samples
        .iter()
        .map(|sample| format!("{}\n", write_sample(sample)))
        .collect()
}

/// Reads [`to_lines`]; a line a crash cut short is left out.
pub fn from_lines(text: &str) -> Vec<Sample> {
    let samples = text
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter_map(|value| value.as_object().map(read_sample))
        .collect();
    normalize(samples)
}
