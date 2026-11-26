//! Oracle test: the Rust argv builder against the 336 recorded `$TS` cases.

use serde_json::Value;
use sx_contracts::os::Os;
use sx_ffmpeg::{
    CaptureRect, FfmpegOptions, PlatformSources, RecordingArgsInput, build_recording_args,
    recording::DdagrabSource,
};

const ORACLE: &str = include_str!("../../../fixtures/oracle/ffmpeg/recording-args.json");

/// Reads an integer field of a JSON object (0 when absent).
fn int(v: &Value, key: &str) -> i32 {
    v.get(key)
        .and_then(Value::as_i64)
        .and_then(|n| i32::try_from(n).ok())
        .unwrap_or(0)
}

/// Reads a `{x,y,width,height}` object.
fn rect(v: &Value) -> CaptureRect {
    CaptureRect {
        x: int(v, "x"),
        y: int(v, "y"),
        width: int(v, "width"),
        height: int(v, "height"),
    }
}

/// Covers: [F-REC-13], [F-REC-14]
#[test]
fn oracle_recording_argv_equal() -> Result<(), String> {
    let doc: Value = serde_json::from_str(ORACLE).map_err(|e| e.to_string())?;
    let cases = doc.get("cases").and_then(Value::as_array).ok_or("no cases")?;
    // Every case must match exactly; collect all mismatches so a failure shows the full picture
    let mut failures = Vec::new();
    // Walk every recorded case
    for (n, case) in cases.iter().enumerate() {
        let input = case.get("input").ok_or("no input")?;
        let options: FfmpegOptions =
            serde_json::from_value(input.get("options").cloned().ok_or("no options")?)
                .map_err(|e| e.to_string())?;
        // The oracle names the platform in lower case
        let platform = match input.get("platform").and_then(Value::as_str) {
            Some("windows") => Os::Windows,
            Some("macos") => Os::Macos,
            Some("linux") => Os::Linux,
            // An unknown platform is a broken oracle, not a case to skip
            other => return Err(format!("case {n}: unknown platform {other:?}")),
        };
        // The oracle only carries a ddagrab source
        let sources = input
            .get("sources")
            .and_then(|s| s.get("ddagrab"))
            .map(|d| PlatformSources {
                ddagrab: Some(DdagrabSource {
                    output_index: int(d, "outputIndex"),
                    area: d.get("area").map(rect).unwrap_or_default(),
                }),
                ..PlatformSources::default()
            });
        let request = RecordingArgsInput {
            options,
            platform,
            is_recording: input.get("isRecording").and_then(Value::as_bool).unwrap_or(false),
            is_lossless: input.get("isLossless").and_then(Value::as_bool).unwrap_or(false),
            input_path: input.get("inputPath").and_then(Value::as_str).map(str::to_owned),
            output_path: input
                .get("outputPath")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            fps: input.get("fps").and_then(Value::as_f64).unwrap_or(0.0),
            capture_area: input.get("captureArea").map(rect).unwrap_or_default(),
            draw_cursor: input.get("drawCursor").and_then(Value::as_bool).unwrap_or(false),
            duration: input.get("duration").and_then(Value::as_f64),
            sources,
            extras: None,
        };
        let expected: Vec<String> = case
            .get("args")
            .and_then(Value::as_array)
            .ok_or("no args")?
            .iter()
            .filter_map(|a| a.as_str().map(str::to_owned))
            .collect();
        let actual = build_recording_args(&request).unwrap_or_default();
        // Keep going on a mismatch so the report lists them all
        if actual != expected {
            failures.push(format!(
                "case {n}: expected {expected:?}\n          actual   {actual:?}"
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{}/{} cases differ:\n{}",
        failures.len(),
        cases.len(),
        failures.join("\n")
    );
    assert_eq!(cases.len(), 336);
    Ok(())
}
