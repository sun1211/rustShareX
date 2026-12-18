//! The JSON a run writes: the same keys as `cargo xtask resource` (`scenario`, `runs`, `median`, `p50`, `p95`, `min`, `max`,
//! `groups`, `notes`, `machine`, `os`, `commit`), so the P1 reader can load it. One run, so every statistic is that run.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use serde_json::{Map, Value, json};

use crate::scenario::Outcome;

/// The first line the OS tool `program args…` prints, or `unknown`.
fn first_line(program: &str, args: &[&str]) -> String {
    Command::new(program)
        .args(args)
        .output()
        .ok()
        .and_then(|out| String::from_utf8(out.stdout).ok())
        .and_then(|text| text.lines().next().map(str::to_owned))
        .unwrap_or_else(|| "unknown".to_owned())
}

/// The metrics as a JSON object: a number, or `null` for a value that could not be measured.
fn metric_object(metrics: &BTreeMap<String, Option<f64>>) -> Value {
    let mut map = Map::new();
    // Names stay in sorted order, as in the P1 files
    for (name, value) in metrics {
        map.insert(name.clone(), value.map_or(Value::Null, |v| json!(v)));
    }
    Value::Object(map)
}

/// Writes `outcome` of `variant` to `path` (parent folders are created).
pub fn write(path: &Path, variant: &str, outcome: &Outcome, extra_notes: &[String]) -> Result<(), String> {
    let stats = metric_object(&outcome.metrics);
    let mut notes: Vec<String> = outcome.notes.clone();
    notes.extend(extra_notes.iter().cloned());
    let document = json!({
        "scenario": format!("g0-{variant}"),
        "commit": first_line("git", &["rev-parse", "--short", "HEAD"]),
        "machine": first_line("sysctl", &["-n", "machdep.cpu.brand_string"]),
        "os": format!("macOS {}", first_line("sw_vers", &["-productVersion"])),
        "runs": [{ "label": variant, "metrics": stats.clone() }],
        "median": stats.clone(),
        "p50": stats.clone(),
        "p95": stats.clone(),
        "min": stats.clone(),
        "max": stats,
        "groups": {},
        "notes": notes,
    });
    // The output folder may not exist yet
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    let text = serde_json::to_string_pretty(&document).map_err(|error| error.to_string())?;
    std::fs::write(path, text).map_err(|error| format!("{}: {error}", path.display()))
}
