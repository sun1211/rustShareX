//! `cargo xtask resource --report [--full] [--bin PATH] [--out DIR]`: builds the release app, measures it and writes one report.
//!
//! Original: none; owner's request of 2026-12-25. The scenarios that type keys (`hotkey-real`, `soak-real`, `peak-real`) are left
//! out, because they would type into whatever the person has open.

use super::report::read_results;
use super::sample::{MacSampler, Sampler};
use super::scenario::Scenario;
use super::{flag_value, target_dir};
use std::path::PathBuf;
use std::process::Command;

/// One scenario of the report.
pub(crate) struct Step {
    /// Which.
    pub scenario: Scenario,
    /// How often.
    pub runs: usize,
    /// Seconds of the CPU window, when it is not the one of the gate.
    pub window: Option<u64>,
}

/// What the report measures. The short one takes about 7 minutes; `full` has the runs and the 5 minute windows of the gates.
pub(crate) fn plan(full: bool) -> Vec<Step> {
    // The runs of the short report
    [
        (Scenario::Size, 1),
        (Scenario::StartSilent, 5),
        (Scenario::StartWindow, 5),
        (Scenario::WakeMain, 5),
        (Scenario::IdleReal, 1),
        (Scenario::IdleWindow, 1),
    ]
    .into_iter()
    .map(|(scenario, short)| {
        let idle = matches!(scenario, Scenario::IdleReal | Scenario::IdleWindow);
        Step {
            scenario,
            // The gates say how often
            runs: if full { scenario.default_runs() } else { short },
            window: (idle && !full).then_some(60),
        }
    })
    .collect()
}

/// Builds the release app and gives its path.
fn build() -> Result<PathBuf, String> {
    println!("$ cargo build --release -p sharex-desktop");
    let status = Command::new("cargo")
        .args(["build", "--release", "-p", "sharex-desktop"])
        .status()
        .map_err(|error| format!("cannot start cargo: {error}"))?;
    // cargo said why
    if !status.success() {
        return Err("the release build failed".to_owned());
    }
    Ok(target_dir().join(format!("release/sharex-desktop{}", std::env::consts::EXE_SUFFIX)))
}

/// Runs the command. A number above its limit is shown in the report and is no error; `--check` is the gate.
pub(crate) fn run(args: &[String]) -> Result<(), String> {
    let running = MacSampler.other_instances()?;
    // A second start would wake that one instead of the app that is measured
    if !running.is_empty() {
        return Err(format!(
            "close the ShareX that is running first (pid {running:?})"
        ));
    }
    let bin = flag_value(args, "--bin")?.map_or_else(build, |path| Ok(PathBuf::from(path)))?;
    let out = flag_value(args, "--out")?.map_or_else(|| target_dir().join("resource-report"), PathBuf::from);
    let steps = plan(args.iter().any(|arg| arg == "--full"));
    let mut failed = Vec::new();
    // One after the other, because they would disturb each other
    for step in &steps {
        let name = step.scenario.name();
        // A number of an earlier build must not stand in this report
        let _ = std::fs::remove_file(out.join(format!("{name}.json")));
        let mut words = vec!["--scenario".to_owned(), name.to_owned()];
        words.extend(["--runs".to_owned(), step.runs.to_string()]);
        words.extend(["--bin".to_owned(), bin.to_string_lossy().into_owned()]);
        words.extend(["--out".to_owned(), out.to_string_lossy().into_owned()]);
        // One short look at the load of the machine; the report says when it was busy
        words.extend(["--quiet-wait", "0", "--quiet-window", "3"].map(str::to_owned));
        words.extend(
            step.window
                .iter()
                .flat_map(|secs| ["--window".to_owned(), secs.to_string()]),
        );
        // The others can still be measured
        if let Err(why) = super::run(&words) {
            println!("xtask resource: {name} failed: {why}");
            failed.push(name);
        }
    }
    // Also without the last scenario the file is there and complete
    super::write_report(&out)?;
    let report = out.join("report.md");
    let text = std::fs::read_to_string(&report).map_err(|error| error.to_string())?;
    // The table at the start is the answer; the details stay in the file
    println!("\n{}", text.split("\n## ").next().unwrap_or_default());
    println!(
        "Report: {} ({} scenarios)",
        report.display(),
        read_results(&out).len()
    );
    // The table has gaps then
    if !failed.is_empty() {
        return Err(format!("not measured: {}", failed.join(", ")));
    }
    Ok(())
}
