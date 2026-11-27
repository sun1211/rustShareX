//! `cargo xtask budget [--update] [--no-run]`: runs the criterion benches and holds their medians to the budgets.
//!
//! Original: none. Ported from: `$TS packages/canvaskit/bench/baseline.json` (card R3-18).

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

/// Budget file, one `[[bench]]` row per bench id.
const BUDGETS: &str = "xtask/budgets/imaging.toml";
/// A median may be this much slower than the last accepted Rust run.
const RUST_SLACK: f64 = 1.20;
/// A median may be this much slower than the `$TS` number.
const TS_SLACK: f64 = 2.0;
/// Below this many milliseconds a bench measures the picture copy, not the effect, so only the ratio to the accepted run counts.
const NOISE_FLOOR_MS: f64 = 1.0;

/// One budget row.
#[derive(Debug, PartialEq)]
struct Row {
    id: String,
    ts_ms: f64,
    rust_ms: f64,
}

/// Parses the `[[bench]]` rows of the budget file.
fn parse_rows(text: &str) -> Result<Vec<Row>, String> {
    let doc: toml::Table = text.parse().map_err(|e| format!("{BUDGETS}: {e}"))?;
    let mut rows = Vec::new();
    // Every row needs an id and both numbers.
    for entry in doc
        .get("bench")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
    {
        let id = entry
            .get("id")
            .and_then(toml::Value::as_str)
            .ok_or("a bench row has no `id`")?;
        // TOML integers and floats are both accepted.
        let number = |key: &str| {
            let value = entry.get(key);
            value
                .and_then(toml::Value::as_float)
                .or_else(|| value.and_then(toml::Value::as_integer).map(|i| i as f64))
                .ok_or(format!("bench `{id}` has no number `{key}`"))
        };
        rows.push(Row {
            id: id.to_owned(),
            ts_ms: number("ts_ms")?,
            rust_ms: number("rust_ms")?,
        });
    }
    Ok(rows)
}

/// Medians in milliseconds by bench id (`group > function`), read from `<dir>/<group>/<function>/<baseline>/estimates.json`.
fn read_medians(dir: &Path, baseline: &str) -> Result<BTreeMap<String, f64>, String> {
    let mut out = BTreeMap::new();
    // Criterion nests one folder per group, then one per bench function.
    for group in std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .flatten()
    {
        // Files such as `report` are not groups.
        if !group.path().is_dir() {
            continue;
        }
        // Each bench function of the group.
        for function in std::fs::read_dir(group.path())
            .map_err(|e| e.to_string())?
            .flatten()
        {
            let file = function.path().join(baseline).join("estimates.json");
            // A folder without the baseline (for example `report`) is skipped.
            let Ok(text) = std::fs::read_to_string(&file) else {
                continue;
            };
            let json: serde_json::Value =
                serde_json::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))?;
            let nanos = json["median"]["point_estimate"]
                .as_f64()
                .ok_or(format!("{}: no median", file.display()))?;
            let id = format!(
                "{} > {}",
                group.file_name().to_string_lossy(),
                function.file_name().to_string_lossy()
            );
            out.insert(id, nanos / 1_000_000.0);
        }
    }
    Ok(out)
}

/// Compares the medians with the rows; returns one message per broken budget.
fn check(rows: &[Row], medians: &BTreeMap<String, f64>) -> Vec<String> {
    let mut failures = Vec::new();
    // Every budget row needs a measurement and must hold both limits.
    for row in rows {
        // A missing measurement means the bench was renamed or removed.
        let Some(ms) = medians.get(&row.id) else {
            failures.push(format!("{}: no measurement", row.id));
            continue;
        };
        // 2x the `$TS` number is the hard parity limit.
        // A sub-millisecond effect is a no-op on a copied picture; its ratio to `$TS` is noise
        if *ms > row.ts_ms * TS_SLACK && *ms > NOISE_FLOOR_MS {
            failures.push(format!(
                "{}: {ms:.2} ms is more than {TS_SLACK}x the `$TS` {:.2} ms",
                row.id, row.ts_ms
            ));
        }
        // `rust_ms = 0` means no run was accepted yet, so only the `$TS` limit applies.
        if row.rust_ms > 0.0 && *ms > row.rust_ms * RUST_SLACK {
            failures.push(format!(
                "{}: {ms:.2} ms is more than 20% over the accepted {:.2} ms",
                row.id, row.rust_ms
            ));
        }
    }
    failures
}

/// Writes the measured medians into the `rust_ms` lines of the budget text, keeping every comment.
fn update(text: &str, medians: &BTreeMap<String, f64>) -> String {
    let mut out = Vec::new();
    let mut current: Option<f64> = None;
    // The `id` line selects the median for the `rust_ms` line that follows it.
    for line in text.lines() {
        let trimmed = line.trim_start();
        // A new row starts at its `id` line.
        if let Some(rest) = trimmed.strip_prefix("id = \"") {
            current = rest.split('"').next().and_then(|id| medians.get(id)).copied();
        }
        // Replace the number, keep the trailing comment.
        if trimmed.starts_with("rust_ms")
            && let Some(ms) = current.take()
        {
            let comment = line
                .find('#')
                .map_or(String::new(), |i| format!("  {}", &line[i..]));
            out.push(format!("rust_ms = {ms:.2}{comment}"));
            continue;
        }
        out.push(line.to_owned());
    }
    out.join("\n") + "\n"
}

/// Entry point.
pub fn run(args: &[String]) -> Result<(), String> {
    let flag = |name: &str| args.iter().any(|a| a == name);
    // `--no-run` reuses the last criterion results (tests and quick reruns).
    if !flag("--no-run") {
        println!(
            "$ cargo bench --benches -p sx-codecs -p sx-effects -p sx-annotations -- --save-baseline current"
        );
        let status = Command::new("cargo")
            .args([
                "bench",
                "--benches",
                "-p",
                "sx-codecs",
                "-p",
                "sx-effects",
                "-p",
                "sx-annotations",
                "--",
                "--save-baseline",
                "current",
            ])
            .status()
            .map_err(|e| format!("cannot start cargo: {e}"))?;
        // A failing bench build is a failing budget.
        if !status.success() {
            return Err("`cargo bench` failed".into());
        }
    }
    let text = std::fs::read_to_string(BUDGETS).map_err(|e| format!("{BUDGETS}: {e}"))?;
    let rows = parse_rows(&text)?;
    let medians = read_medians(Path::new("target/criterion"), "current")?;
    // One line per row: the numbers side by side.
    for row in &rows {
        let rust = medians
            .get(&row.id)
            .map_or("n/a".to_owned(), |ms| format!("{ms:.2}"));
        println!(
            "{:<48} rust {rust:>10} ms | $TS {:>10.2} ms | accepted {:>10.2} ms",
            row.id, row.ts_ms, row.rust_ms
        );
    }
    // `--update` accepts the measured numbers instead of judging them (owner review required).
    if flag("--update") {
        std::fs::write(BUDGETS, update(&text, &medians)).map_err(|e| format!("{BUDGETS}: {e}"))?;
        println!("xtask budget: rust_ms updated; review the diff");
        // Nothing is judged on an update.
        return Ok(());
    }
    let failures = check(&rows, &medians);
    // Report every broken budget at once.
    if failures.is_empty() {
        println!("xtask budget: ok ({} benches)", rows.len());
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "[[bench]]\nid = \"g > a\"\nts_ms = 100.0\nrust_ms = 0  # first run\n\n[[bench]]\nid = \"g > b\"\nts_ms = 10\nrust_ms = 5.0\n";

    fn medians(a: f64, b: f64) -> BTreeMap<String, f64> {
        BTreeMap::from([("g > a".to_owned(), a), ("g > b".to_owned(), b)])
    }

    #[test]
    fn rows_parse_with_integer_and_float_numbers() {
        // Criterion: both number styles are read.
        let rows = parse_rows(TEXT).unwrap();
        assert_eq!(
            rows[1],
            Row {
                id: "g > b".into(),
                ts_ms: 10.0,
                rust_ms: 5.0
            }
        );
        assert!(parse_rows("[[bench]]\nid = \"x\"\n").is_err());
    }

    #[test]
    fn within_budget_passes_and_each_limit_fails_alone() {
        // Criterion: fast enough passes; 2x `$TS` fails; 20 % over the accepted run fails; a missing bench fails.
        let rows = parse_rows(TEXT).unwrap();
        assert!(check(&rows, &medians(50.0, 5.5)).is_empty());
        assert_eq!(check(&rows, &medians(250.0, 5.0)).len(), 1);
        assert_eq!(check(&rows, &medians(50.0, 6.5)).len(), 1);
        assert_eq!(check(&rows, &BTreeMap::new()).len(), 2);
    }

    #[test]
    fn update_rewrites_only_rust_ms_and_keeps_comments() {
        // Criterion: measured numbers land in their own row; the comment stays.
        let text = update(TEXT, &medians(12.345, 4.0));
        assert!(text.contains("rust_ms = 12.35  # first run"));
        assert!(text.contains("rust_ms = 4.00"));
        assert!(text.contains("ts_ms = 100.0"));
    }

    #[test]
    fn medians_are_read_from_a_criterion_tree() {
        // Criterion: `<group>/<function>/<baseline>/estimates.json` becomes `group > function` in milliseconds.
        let dir = std::env::temp_dir().join(format!("xtask-budget-{}", std::process::id()));
        let leaf = dir.join("g").join("f").join("current");
        std::fs::create_dir_all(&leaf).unwrap();
        std::fs::write(
            leaf.join("estimates.json"),
            "{\"median\":{\"point_estimate\":2500000.0}}",
        )
        .unwrap();
        std::fs::create_dir_all(dir.join("report")).unwrap();
        let found = read_medians(&dir, "current").unwrap();
        assert_eq!(found.get("g > f"), Some(&2.5));
        assert_eq!(found.len(), 1);
    }
}
