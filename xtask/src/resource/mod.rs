//! `cargo xtask resource`: the measurement harness of plan v6 (card P1).
//!
//! Original: none. Spec: `docs/plan/v6/PLAN_v6_improve_resource_consume.md` §5.1 card P1, recipes RR-2 … RR-10 (§13.4).
//!
//! ```text
//! cargo xtask resource --scenario <name> [--runs N] [--bin PATH] [--window SECS] [--app PATH] [--out DIR]
//!                       [--quiet-window SECS] [--quiet-wait SECS]
//! cargo xtask resource --report [--full] [--bin PATH] [--out DIR]     (builds, measures, writes one report)
//! cargo xtask resource --check [--budget FILE] [--out DIR]
//! ```
//!
//! Scenarios: `start-silent`, `start-window`, `idle-real` (the gate scenario), `idle-first-run`, `idle-tray`,
//! `idle-matrix`, `idle-window`, `wake-main`, `size` on the release build (`--bin`, default `<target>/release/sharex-desktop`);
//! A scenario other than `size` records the load of the machine beside its numbers (`quiet`, rule N1 of revision 6: information,
//! never a refusal).
//! `wake-capture` and `soak-35` on the e2e build (default `<target>/e2e/sharex-desktop`). `<target>` is `CARGO_TARGET_DIR`
//! or `target`. Runs default to 10 for latencies and 3 for states (plan §1.2).
//!
//! Every launch uses a fresh personal and documents folder, `SHAREX_PERF=1` and `SHAREX_PERF_FILE`, and is stopped by its
//! own pid. Every scenario except `idle-first-run` seeds the tray state of RR-2 (`ShowStartScreen` false, after-capture job
//! save-only). Samples go through the OS tools only (`footprint`, `ps`, `lsof`, `top`, argv, never a shell).
//!
//! # Quiet check (plan v7 D-03)
//!
//! Before a scenario that starts the app the harness looks at the machine: a 30 s `top`, quiet meaning no other process above
//! 10 % CPU. When it is not quiet it waits 10 minutes and looks again, three looks in all, then takes the run anyway and flags it
//! `loaded` (`load.quiet` is false in the results file and `--check` puts `loaded` on its verdict lines). `--quiet-window` sets
//! the length of the look and `--quiet-wait` the pause between looks (0 means one look and no wait).
//!
//! # Finished runs (row N-33)
//!
//! Each run is appended to `<out>/<scenario>.jsonl`, one JSON line, the moment it ends. The summary `<scenario>.json` below is
//! built from that file, also when a later run fails: it then holds the runs that finished and a note that says it is
//! incomplete. A new invocation of the same scenario starts the file again.
//!
//! # Results
//!
//! `<out>/<scenario>.json` (`<out>` defaults to `<target>/resource`) and `<out>/report.md`:
//!
//! ```text
//! { "scenario": "idle-real", "commit": "<--commit, else the short hash of HEAD>", "os": "macOS 27.3", "machine": "Apple M1",
//!   "runs":   [ { "label": "", "metrics": { "<name>": <number or null>, ... } }, ... ],
//!   "median": { "<name>": <number>, ... },   // the ceil(n/2)-th smallest of the runs that measured it
//!   "p50":    { ... },                        // the same number
//!   "p95":    { ... },                        // the ceil(0.95 n)-th smallest
//!   "min": { ... }, "max": { ... },
//!   "groups": { "<label>": { "runs": n, "median": {...}, "min": {...}, "max": {...} } },  // idle-matrix only
//!   "notes":  [ "<what the reader must know>", ... ] }
//! ```
//!
//! A metric whose value is `null` was not measured (a perf mark the build does not write); it is never `0`. A metric named
//! `T…` is a gate id of plan §1.2 and is what `--check` compares; the other names are raw readings.
//!
//! # Units
//!
//! `footprint` prints sizes in powers of 1024, so `*_mb` footprint metrics and the gates T1a to T1e are in MiB (the plan's
//! "MB" of `footprint -p`). T4a to T4c are decimal megabytes (10^6 bytes: the plan's 43.7 MB is 43,745,768 B). Times are
//! milliseconds except `T3f` (seconds of CPU).
//!
//! # `top` columns
//!
//! Read from two real runs on the release app (2026-12-18, raw text in the E-02 handoff). `top -l 2 -s <n> -pid <pid>
//! -stats pid,cpu,idlew,power,threads,ports` prints two samples `n` seconds apart. Real output, `-s 10`:
//!
//! ```text
//! PID    %CPU IDLEW POWER #TH #PORTS
//! 69144  0.0  83    0.0   20  293
//! PID    %CPU IDLEW POWER #TH #PORTS
//! 69144  0.1  102+  0.1   20  293
//! ```
//!
//! **`IDLEW` is a counter of interrupt wake-ups from idle since the process started, not a count over the window**: the
//! `-s 5` run before it ended on `83+` and this run began on `83`. A trailing `+` means the counter grew since the sample
//! before. The wake-ups of a window are the growth between the two samples (here 19 in 10 s, 1.9 a second), which is what
//! `wakeups_per_s` holds; the raw counter is `wakeups_total`. `%CPU` and `POWER` describe the interval, `#TH` and `#PORTS`
//! are the counts at the sample. The harness takes its CPU gate (T2a) from `ps -o time` before and after the window,
//! because `ps` counts 10 ms steps over the whole window and `top` prints one decimal of a percent.
//!
//! `footprint` prints whole megabytes from 10 MB up (`50 MB` is 49.5 to 50.5), so that reading is exact to about 0.5 MB. The
//! idle scenarios therefore also store `footprint_<at>_bytes` (the exact value, from `physfoot`, else `footprint -f bytes`),
//! and the gates T1a, T1b and T1d are computed from the bytes (plan v7 D-01): 41,943,041 B fails a hard gate of 40 MB.
//!
//! # Gates not filled by a run here
//!
//! `T1e` (50 window cycles) and `T2c` (egui frames in 5 s) need design B and the control channel and are filled by the
//! cards that own them. `T3d` (idle → active from the UI-up linger) and the wake from Down need design B; `wake-main`
//! measures the state the app has today and says so in its notes. `T3e` is the real hotkey (card P4); `wake-capture` is
//! the control-channel regression of it.

pub(crate) mod all;
pub(crate) mod hotkey;
pub(crate) mod quiet;
pub(crate) mod report;
pub(crate) mod sample;
pub(crate) mod scenario;
pub(crate) mod size;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use report::{Outcome, Verdict, check_in_scope, read_results, read_runs, render_report, results_json};
use sample::MacSampler;
use scenario::{Ctx, Scenario};

/// The budget file: one `[[gate]]` row per gate id of plan §1.2.
const BUDGET: &str = "xtask/budgets/resource.toml";

/// The target folder: `CARGO_TARGET_DIR`, or `target` beside the workspace.
fn target_dir() -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| PathBuf::from("target"), PathBuf::from)
}

/// The first line of `program args…`, or `unknown`.
fn first_line(program: &str, args: &[&str]) -> String {
    Command::new(program)
        .args(args)
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .and_then(|text| text.lines().next().map(|l| l.trim().to_owned()))
        .filter(|l| !l.is_empty())
        .unwrap_or_else(|| "unknown".to_owned())
}

/// The value after `--name`, if the flag is there.
fn flag_value<'a>(args: &'a [String], name: &str) -> Result<Option<&'a str>, String> {
    // The flag may be absent; when present it needs a value after it
    let Some(at) = args.iter().position(|a| a == name) else {
        return Ok(None);
    };
    args.get(at + 1)
        .map(|v| Some(v.as_str()))
        .ok_or(format!("{name} needs a value"))
}

/// The longest label `--commit` takes: a full SHA-1 id.
const COMMIT_LABEL_MAX: usize = 40;

/// The commit a results file is labelled with (row N-22): the value of `--commit`, else the checkout's HEAD from `head`.
///
/// The harness runs the binary it is given (`--bin`), and that binary may be a build of another commit than the checkout's
/// HEAD (the `$BASE` build of a worktree); the flag says which commit the numbers belong to. The label goes into the results
/// JSON and `report.md` as it is, so it must be a plain id: letters, digits, `.`, `-` and `_`, 1 to 40 of them.
pub(crate) fn commit_label(args: &[String], head: impl FnOnce() -> String) -> Result<String, String> {
    // No flag: the checkout's HEAD, as before; git is asked only here
    let Some(label) = flag_value(args, "--commit")? else {
        return Ok(head());
    };
    // A label that is empty, too long or holds anything else than id characters is refused, not cleaned
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_');
    // The error names the flag and the rule, and the value it refused, so the person can correct the line
    if label.is_empty() || label.len() > COMMIT_LABEL_MAX || !label.chars().all(plain) {
        return Err(format!(
            "--commit: `{label}` is not a plain id (1 to {COMMIT_LABEL_MAX} of letters, digits, `.`, `-`, `_`)"
        ));
    }
    Ok(label.to_owned())
}

/// The quiet check of this invocation: the numbers of D-03, with the two flags that shorten them.
pub(crate) fn quiet_policy(args: &[String]) -> Result<quiet::QuietPolicy, String> {
    let mut policy = quiet::QuietPolicy::D03;
    // `--quiet-window SECS`: how long one look at the machine lasts; a look of 0 s reads nothing
    if let Some(text) = flag_value(args, "--quiet-window")? {
        policy.window_secs = text.parse::<u64>().ok().filter(|secs| *secs > 0).ok_or(format!(
            "--quiet-window: `{text}` is not a number of seconds above 0"
        ))?;
    }
    // `--quiet-wait SECS`: the pause between looks; 0 means a single look (looking again at once would see the same machine)
    if let Some(text) = flag_value(args, "--quiet-wait")? {
        let secs = text
            .parse::<u64>()
            .map_err(|e| format!("--quiet-wait: `{text}`: {e}"))?;
        policy.wait = Duration::from_secs(secs);
        // No pause means no point in looking again
        if secs == 0 {
            policy.tries = 1;
        }
    }
    Ok(policy)
}

/// `cargo xtask resource …`
pub(crate) fn run(args: &[String]) -> Result<(), String> {
    // `--report`: build, measure everything and write one report
    if args.iter().any(|a| a == "--report") {
        return all::run(args);
    }
    let out_dir = flag_value(args, "--out")?.map_or_else(|| target_dir().join("resource"), PathBuf::from);
    // `--check`: compare what the runs left in the folder with the budget file
    if args.iter().any(|a| a == "--check") {
        let budget_path = flag_value(args, "--budget")?.unwrap_or(BUDGET);
        // `--scope ci` is the CI job: only the rows of that scope can fail it; no flag judges every row
        let scope = flag_value(args, "--scope")?;
        // A scope the budgets file does not use would silently demote every row
        if let Some(name) = scope.filter(|name| !matches!(*name, "ci" | "local")) {
            return Err(format!("--scope: `{name}` is not `ci` or `local`"));
        }
        let verdict = check_folder(Path::new(budget_path), &out_dir, scope)?;
        // The lines say which gate broke; the exit code is the verdict
        for line in &verdict.lines {
            println!("{line}");
        }
        // The verdict is the exit code; the FAIL lines above name the gate
        return if verdict.exit_code == 0 {
            Ok(())
        } else {
            Err("a hard gate or a ratchet is broken (lines marked FAIL above)".to_owned())
        };
    }
    // `--quiet-check` only reads the machine (the monitor of the owner's session asks it every few minutes)
    if args.iter().any(|a| a == "--quiet-check") {
        return quiet::status(&MacSampler);
    }
    let name = flag_value(args, "--scenario")?.ok_or(format!(
        "usage: cargo xtask resource --report [--full] | --scenario <{}> [--commit <id>] [--phase both|captures|editor] [--window-open] | --check [--scope ci|local] | --quiet-check",
        Scenario::ALL.map(Scenario::name).join("|")
    ))?;
    let scenario = Scenario::parse(name).ok_or(format!("unknown scenario `{name}`"))?;
    let runs = flag_value(args, "--runs")?
        .map(|v| v.parse::<usize>().map_err(|e| format!("--runs: {e}")))
        .transpose()?
        .unwrap_or_else(|| scenario.default_runs());
    let window_secs = flag_value(args, "--window")?
        .map(|v| v.parse::<u64>().map_err(|e| format!("--window: {e}")))
        .transpose()?;
    // The build to run: the e2e build for the control-channel scenarios, the release build for the others
    let bin = flag_value(args, "--bin")?.map_or_else(
        || {
            // The control-channel scenarios run on the e2e build, the others on the release build
            let build = if scenario.needs_e2e() { "e2e" } else { "release" };
            target_dir()
                .join(build)
                .join(format!("sharex-desktop{}", std::env::consts::EXE_SUFFIX))
        },
        PathBuf::from,
    );
    // The binary must exist before any time is spent
    if !bin.is_file() {
        return Err(format!(
            "{}: no such binary (build it, or pass --bin)",
            bin.display()
        ));
    }
    // The load of the machine is looked at before the run (plan v7 D-03): up to three looks of 30 s with 10 minutes between them,
    // then the run is taken anyway and flagged. A busy machine never refuses a run (rule N1). `size` reads a file, so no load
    // changes it and it makes no check
    let policy = quiet_policy(args)?;
    let load = scenario.launches_app().then(|| {
        quiet::await_quiet(
            &MacSampler,
            &policy,
            &mut || first_line("uptime", &[]),
            &mut std::thread::sleep,
        )
    });
    // Which half of the soak to make (only `soak-35` accepts the flag)
    let phase = soak_phase(args, scenario)?;
    // Every finished run is appended to this file at once (row N-33); a new invocation starts it again
    let runs_file = out_dir.join(results_file_name(scenario, phase).replace(".json", ".jsonl"));
    std::fs::create_dir_all(&out_dir).map_err(|e| format!("{}: {e}", out_dir.display()))?;
    std::fs::write(&runs_file, "").map_err(|e| format!("{}: {e}", runs_file.display()))?;
    let ctx = Ctx {
        bin: bin.clone(),
        sampler: &MacSampler,
        runs,
        window_secs,
        app_bundle: flag_value(args, "--app")?.map(PathBuf::from),
        by_crate: args.iter().any(|a| a == "--by-crate"),
        phase,
        // The raw `footprint` and `vmmap` text of the soak goes next to its results
        samples_dir: (scenario == Scenario::Soak35).then(|| out_dir.join("soak-samples")),
        runs_file: Some(runs_file.clone()),
        hotkey: hotkey_options(args, scenario)?,
    };
    println!(
        "xtask resource: {} on {} ({runs} run(s))",
        scenario.name(),
        bin.display()
    );
    let result = scenario::run(&ctx, scenario);
    // What finished is what the file holds: the summary is built from it, so a run that failed takes none of the others with it
    let mut outcome = result.as_ref().map_or_else(|_| Outcome::default(), Clone::clone);
    outcome.runs = read_runs(&runs_file)?;
    // A scenario that stopped has nothing to summarise when no run finished; the error is the answer
    if let Err(why) = &result {
        // No finished run, no summary
        if outcome.runs.is_empty() {
            return Err(why.clone());
        }
        outcome.notes.push(format!(
            "incomplete: {} run(s) finished, then the scenario stopped: {why}",
            outcome.runs.len()
        ));
    }
    // `--update-ratchet` (a human accepts a smaller binary): store this build's size as the ratchet, if it is lower
    if result.is_ok() && args.iter().any(|a| a == "--update-ratchet") {
        update_size_ratchet(scenario, &outcome)?;
    }
    // The document that goes next to the others
    let commit = commit_label(args, || first_line("git", &["rev-parse", "--short", "HEAD"]))?;
    let os = format!("macOS {}", first_line("sw_vers", &["-productVersion"]));
    let machine = first_line("sysctl", &["-n", "machdep.cpu.brand_string"]);
    let mut document = results_json(scenario.name(), &commit, &os, &machine, &outcome);
    // What the machine was doing, so a reader can judge the numbers (null for `size`)
    document["load"] = load.as_ref().map_or(serde_json::Value::Null, quiet::load_json);
    std::fs::create_dir_all(&out_dir).map_err(|e| format!("{}: {e}", out_dir.display()))?;
    let file = out_dir.join(results_file_name(scenario, phase));
    let text = serde_json::to_string_pretty(&document).map_err(|e| e.to_string())?;
    std::fs::write(&file, text).map_err(|e| format!("{}: {e}", file.display()))?;
    // `report.md` is rebuilt from every results file in the folder, with the gate lines when the budget file is there
    write_report(&out_dir)?;
    println!("xtask resource: wrote {}", file.display());
    // The summary of an incomplete scenario is written; the scenario still failed
    result.map(|_| ())
}

/// The `--phase` of a `soak-35` run (row N-26): `both` (the default), `captures` or `editor`.
///
/// Only `soak-35` has halves; the flag on another scenario is an error, not an ignored word.
pub(crate) fn soak_phase(args: &[String], scenario: Scenario) -> Result<scenario::SoakPhase, String> {
    // No flag: the whole soak, as the gate run has always done
    let Some(text) = flag_value(args, "--phase")? else {
        return Ok(scenario::SoakPhase::Both);
    };
    // Another scenario has no halves to choose
    if scenario != Scenario::Soak35 {
        return Err(format!(
            "--phase belongs to --scenario soak-35, not {}",
            scenario.name()
        ));
    }
    // The value is one of the three names
    scenario::SoakPhase::parse(text).ok_or(format!("--phase: `{text}` is not one of both, captures, editor"))
}

/// The options of `hotkey-real`: `--window-open` presses with the main window open instead of the tray state (information
/// only, decision D-02). On another scenario the flag is an error, not an ignored word.
pub(crate) fn hotkey_options(args: &[String], scenario: Scenario) -> Result<hotkey::HotkeyOptions, String> {
    let mut options = hotkey::HotkeyOptions::default();
    // No flag: the tray state, which is the one that judges T3e
    if !args.iter().any(|a| a == "--window-open") {
        return Ok(options);
    }
    // Another scenario has no key presses to make with a window open
    if scenario != Scenario::HotkeyReal {
        return Err(format!(
            "--window-open belongs to --scenario hotkey-real, not {}",
            scenario.name()
        ));
    }
    options.window_open = true;
    Ok(options)
}

/// The name of the results file of a run: the scenario's own, with the phase added for a half soak so that it cannot
/// replace the file of the whole soak.
pub(crate) fn results_file_name(scenario: Scenario, phase: scenario::SoakPhase) -> String {
    // Only a half soak has a suffix
    if scenario == Scenario::Soak35 && phase != scenario::SoakPhase::Both {
        return format!("{}-{}.json", scenario.name(), phase.name());
    }
    format!("{}.json", scenario.name())
}

/// Writes the size of the measured binary into the ratchet of the budget file, rounded up to a kilobyte; only the `size`
/// scenario has one, and the ratchet only goes down (`size::update_ratchet`).
fn update_size_ratchet(scenario: Scenario, outcome: &report::Outcome) -> Result<(), String> {
    // Only the size scenario measures T4a
    if scenario != Scenario::Size {
        return Err("`--update-ratchet` belongs to `--scenario size`".to_owned());
    }
    let megabytes = outcome
        .runs
        .first()
        .and_then(|run| run.metrics.get("T4a").copied().flatten())
        .ok_or("the size run measured no T4a")?;
    // Rounded up to a kilobyte so the build that was accepted passes its own check
    let value = (megabytes * 1000.0).ceil() / 1000.0;
    let text = std::fs::read_to_string(BUDGET).map_err(|e| format!("{BUDGET}: {e}"))?;
    let updated = size::update_ratchet(&text, value)?;
    std::fs::write(BUDGET, updated).map_err(|e| format!("{BUDGET}: {e}"))?;
    println!("xtask resource: the size ratchet of {BUDGET} is now {value} MB");
    Ok(())
}

/// Reads the budget file and the results of `dir` and returns the verdict.
fn check_folder(budget: &Path, dir: &Path, scope: Option<&str>) -> Result<Verdict, String> {
    let text = std::fs::read_to_string(budget).map_err(|e| format!("{}: {e}", budget.display()))?;
    check_in_scope(&text, &read_results(dir), scope)
}

/// Rebuilds `<dir>/report.md` from the results files of the folder.
fn write_report(dir: &Path) -> Result<(), String> {
    let results: Vec<serde_json::Value> = read_results(dir)
        .iter()
        .filter_map(|text| serde_json::from_str(text).ok())
        .collect();
    // The gate lines are part of the report when the budget file can be read
    let verdict = check_folder(Path::new(BUDGET), dir, None).ok();
    let path = dir.join("report.md");
    std::fs::write(&path, render_report(&results, verdict.as_ref()))
        .map_err(|e| format!("{}: {e}", path.display()))
}
