//! Results of a scenario: statistics, the JSON file, `report.md`, and the check against the budget file.
//!
//! Original: none. Spec: plan v6 card P1 ("Output `target/resource/<scenario>.json` … `--check` reads
//! `xtask/budgets/resource.toml` … exits 1 naming the metric when a hard gate or a ratchet is broken; goal misses are
//! printed as warnings").

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::{Map, Value, json};

/// The metrics of one run by name; `None` is a value that could not be measured (a perf mark the build does not write).
pub(crate) type Metrics = BTreeMap<String, Option<f64>>;

/// One run of a scenario.
#[derive(Debug, Clone, Default)]
pub(crate) struct Run {
    /// Names the variant the run belongs to (`-silent -multi` in `idle-matrix`); empty when a scenario has one variant.
    pub label: String,
    /// Everything the run measured.
    pub metrics: Metrics,
}

/// All runs of a scenario and what the reader must know about them.
#[derive(Debug, Clone, Default)]
pub(crate) struct Outcome {
    /// One entry per run, in order.
    pub runs: Vec<Run>,
    /// Plain sentences: a mark the build lacks, a discarded warm-up run, a state the scenario cannot reach yet.
    pub notes: Vec<String>,
}

/// The `p`-th percentile by nearest rank: the `ceil(p × n)`-th smallest value. The **median is the 0.5 percentile**, so
/// for 3 runs it is the 2nd smallest and for 10 runs the 5th; `p50` in the JSON is the same number.
pub(crate) fn percentile(values: &[f64], p: f64) -> Option<f64> {
    // No value, no statistic
    if values.is_empty() {
        return None;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    // Nearest rank, one-based, at least the first value
    let rank = ((p * sorted.len() as f64).ceil() as usize).max(1);
    sorted.get(rank - 1).copied()
}

/// For each metric name, the values of the runs that measured it.
fn columns(runs: &[&Run]) -> BTreeMap<String, Vec<f64>> {
    let mut by_name: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    // A run that could not measure a metric contributes no value to it
    for run in runs {
        for (name, value) in &run.metrics {
            let entry = by_name.entry(name.clone()).or_default();
            // A run that could not measure the metric adds no value to its column
            if let Some(value) = value {
                entry.push(*value);
            }
        }
    }
    by_name
}

/// `{ metric: statistic }` for the runs given; a metric no run measured is `null`.
fn statistic(runs: &[&Run], pick: impl Fn(&[f64]) -> Option<f64>) -> Value {
    let mut map = Map::new();
    // One entry per metric name seen in any run
    for (name, values) in columns(runs) {
        map.insert(name, pick(&values).map_or(Value::Null, |v| json!(v)));
    }
    Value::Object(map)
}

/// The JSON document of one scenario (schema in the module doc of `resource`).
pub(crate) fn results_json(
    scenario: &str,
    commit: &str,
    os: &str,
    machine: &str,
    outcome: &Outcome,
) -> Value {
    let all: Vec<&Run> = outcome.runs.iter().collect();
    let runs: Vec<Value> = outcome.runs.iter().map(run_json).collect();
    // Variants with their own statistics (`idle-matrix`): one group per label, only when there is more than one
    let mut labels: Vec<&str> = outcome.runs.iter().map(|r| r.label.as_str()).collect();
    labels.sort_unstable();
    labels.dedup();
    let mut groups = Map::new();
    // Only a scenario with several variants has groups; a single variant is the document's own statistics
    if labels.len() > 1 {
        // One group of runs per variant label
        for label in &labels {
            let members: Vec<&Run> = outcome.runs.iter().filter(|r| r.label == *label).collect();
            groups.insert(
                (*label).to_owned(),
                json!({
                    "runs": members.len(),
                    "median": statistic(&members, |v| percentile(v, 0.5)),
                    "min": statistic(&members, |v| v.iter().copied().min_by(f64::total_cmp)),
                    "max": statistic(&members, |v| v.iter().copied().max_by(f64::total_cmp)),
                }),
            );
        }
    }
    json!({
        "scenario": scenario,
        "commit": commit,
        "os": os,
        "machine": machine,
        "runs": runs,
        "median": if labels.len() > 1 { json!({}) } else { statistic(&all, |v| percentile(v, 0.5)) },
        "p50": if labels.len() > 1 { json!({}) } else { statistic(&all, |v| percentile(v, 0.5)) },
        "p95": if labels.len() > 1 { json!({}) } else { statistic(&all, |v| percentile(v, 0.95)) },
        "min": if labels.len() > 1 { json!({}) } else { statistic(&all, |v| v.iter().copied().min_by(f64::total_cmp)) },
        "max": if labels.len() > 1 { json!({}) } else { statistic(&all, |v| v.iter().copied().max_by(f64::total_cmp)) },
        "groups": groups,
        "notes": outcome.notes,
    })
}

/// The JSON of one run, as it is stored in `results_json` and, one per line, in the `.jsonl` file of finished runs.
fn run_json(run: &Run) -> Value {
    json!({ "label": run.label, "metrics": run.metrics })
}

/// Appends a finished run to the `.jsonl` file as one line, and makes the OS write it before returning, so that a crash of the
/// harness or of the machine a minute later cannot take it away (row N-33: nine finished runs were lost when run 10 died).
pub(crate) fn append_run(file: &Path, run: &Run) -> Result<(), String> {
    use std::io::Write;
    let mut out = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)
        .map_err(|e| format!("{}: {e}", file.display()))?;
    // One line per run, so a half-written last line (a crash while writing) can be told from the whole ones
    writeln!(out, "{}", run_json(run)).map_err(|e| format!("{}: {e}", file.display()))?;
    // The data, not only the page cache
    out.sync_data().map_err(|e| format!("{}: {e}", file.display()))
}

/// Reads the runs of a `.jsonl` file in the order they finished; a file that is not there holds no run.
pub(crate) fn read_runs(file: &Path) -> Result<Vec<Run>, String> {
    // A scenario that stopped before its first run left no file
    let Ok(text) = std::fs::read_to_string(file) else {
        return Ok(Vec::new());
    };
    let mut runs = Vec::new();
    // One line per run; an empty line is skipped
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let value: Value = serde_json::from_str(line).map_err(|e| format!("{}: {e}", file.display()))?;
        let mut metrics = Metrics::new();
        // `null` is a metric that was not measured, and stays one
        for (name, number) in value["metrics"].as_object().into_iter().flatten() {
            metrics.insert(name.clone(), number.as_f64());
        }
        runs.push(Run {
            label: value["label"].as_str().unwrap_or("").to_owned(),
            metrics,
        });
    }
    Ok(runs)
}

/// What `--check` decided.
#[derive(Debug)]
pub(crate) struct Verdict {
    /// 1 when a hard gate or a ratchet is broken, else 0.
    pub exit_code: u8,
    /// One line per gate: `FAIL` (names the gate), `warn` (goal missed), `ok` or `skip` (not measured).
    pub lines: Vec<String>,
    /// The same as rows of the table at the start of the report.
    pub rows: Vec<String>,
}

/// One row of the table at the start of the report.
fn table_row(row: &toml::Value, id: &str, value: Option<f64>, line: &str) -> String {
    let text = |key: &str| row.get(key).and_then(toml::Value::as_str).unwrap_or("");
    let unit = text("unit");
    let limit =
        |key: &str| number(row, key).map_or_else(|| "-".to_owned(), |limit| format!("{limit} {unit}"));
    let measured = value.map_or_else(|| "not measured".to_owned(), |value| format!("{value:.2} {unit}"));
    // The first word of the line is the verdict; without a number there is none
    let result = value.and_then(|_| line.split_whitespace().next()).unwrap_or("-");
    // A ratchet is the limit of a row that has no other
    let most = if number(row, "hard").is_some() {
        "hard"
    } else {
        "ratchet"
    };
    let (most, goal) = (limit(most), limit("goal"));
    format!(
        "| {} ({id}) | {measured} | {most} | {goal} | {result} |",
        text("what")
    )
}

/// What `check` knows of one gate id: the median, the scenario it came from, the minimum and maximum of the runs when the
/// results file has them (older files have neither), and whether the machine was loaded when the runs were taken (D-03).
type Measured = (f64, String, Option<(f64, f64)>, bool);

/// A value for a verdict line: two decimals, but when that would print the limit itself (`40.00` for 40.000001, the one byte
/// that fails T1a in bytes) as many as it takes to see the difference.
fn shown(value: f64, limit: f64) -> String {
    let short = format!("{value:.2}");
    // Equal after rounding but not equal: show the digits that decide
    if short
        .parse::<f64>()
        .is_ok_and(|v| (v - limit).abs() < f64::EPSILON)
        && (value - limit).abs() > f64::EPSILON
    {
        format!("{value:.6}")
    } else {
        short
    }
}

/// A number of a TOML row, integer or float.
fn number(row: &toml::Value, key: &str) -> Option<f64> {
    let value = row.get(key)?;
    value.as_float().or_else(|| value.as_integer().map(|i| i as f64))
}

/// Holds the median of every gate id in `results` (the text of the JSON files) to the rows of `budget` (the TOML text).
///
/// A row is `id`, `what`, `unit`, and any of `hard` (a median above it fails), `goal` (above it warns) and `ratchet`
/// (above it fails: the value the last accepted build reached); `metric` names the result key when it is not the id, and
/// `scope` (`"ci"` or `"local"`, plan v6 card X1) says whether a CI job enforces the row.
///
/// With `scope = Some("ci")` (a job that runs on another machine than the owner's) only the rows whose `scope` is `"ci"` can
/// fail the job; a row of another scope, or one without a `scope`, that breaks its hard gate or ratchet prints `warn` and
/// does not fail. `None` judges every row, as the owner's machine does.
pub(crate) fn check_in_scope(
    budget: &str,
    results: &[String],
    scope: Option<&str>,
) -> Result<Verdict, String> {
    let doc: toml::Table = budget.parse().map_err(|e| format!("budget file: {e}"))?;
    // 1. The medians by gate id, from every result file
    let mut measured: BTreeMap<String, Measured> = BTreeMap::new();
    // Each results file contributes the medians of its scenario
    for text in results {
        let file: Value = serde_json::from_str(text).map_err(|e| format!("results file: {e}"))?;
        let scenario = file["scenario"].as_str().unwrap_or("?").to_owned();
        // D-03: a run taken after the quiet check gave up says `quiet: false`; a file without the block (older, or `size`) is not marked
        let loaded = file["load"]["quiet"].as_bool() == Some(false);
        // Only numbers count; a `null` median is a metric nobody measured
        if let Some(median) = file["median"].as_object() {
            // Every median entry is a candidate gate value
            for (id, value) in median {
                // Only numbers count; a `null` median is a metric nobody measured
                if let Some(value) = value.as_f64() {
                    // The spread of the runs, only when both ends were written (older files have neither)
                    let spread = file["min"][id.as_str()]
                        .as_f64()
                        .zip(file["max"][id.as_str()].as_f64());
                    measured
                        .entry(id.clone())
                        .or_insert((value, scenario.clone(), spread, loaded));
                }
            }
        }
    }
    // 2. One verdict line per budget row
    let mut lines: Vec<String> = Vec::new();
    let mut rows: Vec<String> = Vec::new();
    let mut failed = false;
    // One verdict line per budget row
    for row in doc
        .get("gate")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
    {
        let id = row
            .get("id")
            .and_then(toml::Value::as_str)
            .ok_or("a gate row has no `id`")?;
        let unit = row.get("unit").and_then(toml::Value::as_str).unwrap_or("");
        let metric = row.get("metric").and_then(toml::Value::as_str).unwrap_or(id);
        // A gate nobody measured is reported, never passed silently
        let Some((value, scenario, spread, loaded)) = measured.get(metric) else {
            lines.push(format!("skip  {id}: not measured"));
            rows.push(table_row(row, id, None, ""));
            continue;
        };
        let (hard, goal, ratchet) = (number(row, "hard"), number(row, "goal"), number(row, "ratchet"));
        // A ratchet may carry a tolerance in the row's unit (the size ratchet allows 0.1 MB = 100 KB)
        let tolerance = number(row, "tolerance").unwrap_or(0.0);
        // What follows the scenario name in every line: a borderline verdict (V6 §1.2) is read from the three numbers
        let mut spread = spread.map_or(String::new(), |(min, max)| {
            format!("; min {min:.2} / median {value:.2} / max {max:.2}")
        });
        // A verdict from a machine that never became quiet is still a verdict, with the mark that says so (D-03)
        if *loaded {
            spread.push_str("; loaded");
        }
        // A row without a scope is a local one: a gate nobody classified never turns another machine's job red
        let row_scope = row.get("scope").and_then(toml::Value::as_str).unwrap_or("local");
        // In a scoped run only the rows of that scope can fail it; the others say what they would have failed as a warning
        let enforced = scope.is_none_or(|wanted| wanted == row_scope);
        // An enforced row says FAIL; a demoted one says warn and why, so the reader of the CI log sees what it would have failed
        let (verdict, note) = if enforced {
            ("FAIL ", String::new())
        } else {
            (
                "warn ",
                format!("; scope {row_scope}: only a warning in this job"),
            )
        };
        // The hard gate and the ratchet fail the check; the goal only warns
        if let Some(limit) = hard.filter(|limit| value > limit) {
            failed |= enforced;
            lines.push(format!(
                "{verdict} {id}: {} {unit} is above the hard gate {limit} {unit} (scenario {scenario}{spread}{note})",
                shown(*value, limit)
            ));
        } else if let Some(limit) = ratchet.filter(|limit| *value > limit + tolerance) {
            failed |= enforced;
            lines.push(format!(
                "{verdict} {id}: {value:.2} {unit} is above the ratchet {limit} {unit} + {tolerance} {unit} (scenario {scenario}{spread}{note})"
            ));
        } else if let Some(limit) = goal.filter(|limit| value > limit) {
            lines.push(format!(
                "warn  {id}: {value:.2} {unit} is above the goal {limit} {unit} (scenario {scenario}{spread})"
            ));
        } else {
            lines.push(format!(
                "ok    {id}: {value:.2} {unit} (scenario {scenario}{spread})"
            ));
        }
        rows.push(table_row(
            row,
            id,
            Some(*value),
            lines.last().map_or("", String::as_str),
        ));
    }
    Ok(Verdict {
        exit_code: u8::from(failed),
        lines,
        rows,
    })
}

/// The Markdown summary of every results file: one table per scenario with min, median, p95 and max of each metric.
pub(crate) fn render_report(results: &[Value], verdict: Option<&Verdict>) -> String {
    let mut out = String::from("# Resource measurements\n\n");
    // The answer first, the details of the scenarios after it
    if let Some(verdict) = verdict {
        out.push_str("| What | Measured | Limit | Goal | Result |\n|---|---|---|---|---|\n");
        // One row per gate
        for row in &verdict.rows {
            out.push_str(row);
            out.push('\n');
        }
        out.push_str("\nMedians. FAIL is above the limit, warn above the goal.\n\n");
    }
    // One section per scenario file
    for file in results {
        out.push_str(&format!(
            "## {}\n\ncommit `{}`, {}, {}, {} run(s)\n\n",
            file["scenario"].as_str().unwrap_or("?"),
            file["commit"].as_str().unwrap_or("?"),
            file["os"].as_str().unwrap_or("?"),
            file["machine"].as_str().unwrap_or("?"),
            file["runs"].as_array().map_or(0, Vec::len),
        ));
        // A scenario with variants prints each variant's median; a single one prints min / median / p95 / max
        if let Some(groups) = file["groups"].as_object().filter(|g| !g.is_empty()) {
            // One table per variant
            for (label, group) in groups {
                out.push_str(&format!(
                    "### {label}\n\n| metric | min | median | max |\n|---|---|---|---|\n"
                ));
                // One row per metric of the variant
                for (name, median) in group["median"].as_object().into_iter().flatten() {
                    out.push_str(&format!(
                        "| {name} | {} | {} | {} |\n",
                        cell(&group["min"][name]),
                        cell(median),
                        cell(&group["max"][name])
                    ));
                }
                out.push('\n');
            }
        } else {
            out.push_str("| metric | min | median | p95 | max |\n|---|---|---|---|---|\n");
            // One row per metric of the scenario
            for (name, median) in file["median"].as_object().into_iter().flatten() {
                out.push_str(&format!(
                    "| {name} | {} | {} | {} | {} |\n",
                    cell(&file["min"][name]),
                    cell(median),
                    cell(&file["p95"][name]),
                    cell(&file["max"][name])
                ));
            }
            out.push('\n');
        }
        // What the reader must know before trusting the numbers
        for note in file["notes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            out.push_str(&format!("- {note}\n"));
        }
        out.push('\n');
    }
    // The gate verdict lines, when a budget was available
    if let Some(verdict) = verdict {
        out.push_str("## Gates\n\n```text\n");
        // One line per gate
        for line in &verdict.lines {
            out.push_str(line);
            out.push('\n');
        }
        out.push_str("```\n");
    }
    out
}

/// A number for a table cell; `null` (not measured) is `n/m`.
fn cell(value: &Value) -> String {
    value
        .as_f64()
        .map_or_else(|| "n/m".to_owned(), |v| format!("{v:.2}"))
}

/// Reads every `*.json` results file of `dir`, sorted by name; an empty or missing folder is an empty list.
pub(crate) fn read_results(dir: &Path) -> Vec<String> {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();
    files
        .iter()
        .filter_map(|path| std::fs::read_to_string(path).ok())
        .collect()
}
