//! `cargo xtask e2e`: builds the e2e app, runs each suite file against it, writes `target/e2e/results.json` and
//! rewrites the result columns of `apps/desktop/tests/e2e/E2E-REPORT.md` (plan R5-07c, App. D §4–§5).
//!
//! Original: none. Ported from: `$TS` `apps/desktop/vitest.e2e.config.ts` (one file at a time) and `e2e/E2E-REPORT.md`.

use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// Folder of the suite files and the report.
const SUITES: &str = "apps/desktop/tests/e2e";
/// The report the runner keeps in sync.
const REPORT: &str = "apps/desktop/tests/e2e/E2E-REPORT.md";
/// The manifest whose `[[test]]` tables declare the suites.
const MANIFEST: &str = "apps/desktop/Cargo.toml";
/// The path a suite uses to find the fake FFmpeg (`cargo xtask fixtures build-fake-ffmpeg` writes it).
const FAKE_FFMPEG: &str = "target/fake-ffmpeg";
/// Marker of a row nobody has ported yet.
const PLACEHOLDER: &str = "(not ported)";

/// The e2e cases that measure the app (a footprint, a latency) and so count only in a quiet environment (row N-28, owner
/// answer S5 of 2026-12-19): `(suite, test)`. The cases that count frames left the list in revision 6 (rule N1: a pass counter
/// does not depend on the load); the toast fade stays, because it judges the spacing of frames in milliseconds. Each carries `#[ignore = "quiet environment only ..."]`, so a
/// normal run reports it as not run; `cargo xtask e2e --quiet` runs exactly these after the quiet check.
pub const QUIET_ONLY: &[(&str, &str)] = &[
    (
        "idle_release",
        "thirty_five_captures_grow_the_footprint_by_at_most_20_mb",
    ),
    (
        "idle_release",
        "five_editor_sessions_grow_the_footprint_by_at_most_5_mb",
    ),
    (
        "idle_release",
        "an_idle_app_returns_to_its_start_footprint_and_draws_no_frame",
    ),
    ("idle_frames", "a_toast_draws_frames_only_while_it_fades"),
    (
        "capture_overlay",
        "the_overlay_appears_within_150_ms_of_the_request",
    ),
];

/// The arguments after `--` that make libtest run exactly the quiet-only cases of `suite` (none for another suite).
pub fn quiet_run_args(suite: &str) -> Vec<String> {
    // The quiet-only cases of this suite, in the order of the list
    let names: Vec<&str> = QUIET_ONLY
        .iter()
        .filter(|(listed, _)| *listed == suite)
        .map(|(_, name)| *name)
        .collect();
    // A suite without any has nothing to run
    if names.is_empty() {
        return Vec::new();
    }
    // `--ignored` runs the marked cases, `--exact` keeps a longer name from matching, one test at a time
    let mut args: Vec<String> = vec!["--ignored".to_owned(), "--exact".to_owned()];
    args.extend(names.iter().map(|name| (*name).to_owned()));
    args.push("--test-threads=1".to_owned());
    args
}

/// What one test did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Passed.
    Pass,
    /// Failed.
    Fail,
    /// Skipped (`#[ignore]`).
    Ignored,
}

/// The name a report row and a Rust test share: lower case, every run of other characters one `_`.
pub fn slug(title: &str) -> String {
    let mut out = String::new();
    // Letters and digits stay; everything else becomes one separator
    for c in title.chars() {
        // A letter or digit is kept in lower case
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('_') {
            out.push('_');
        }
    }
    out.trim_matches('_').to_owned()
}

/// The `test <name> ... <outcome>` lines of libtest output.
pub fn parse_libtest(output: &str) -> Vec<(String, Status)> {
    let mut found = Vec::new();
    // Only result lines have the `test … ... …` shape
    for line in output.lines() {
        // Lines that are not test results (compile output, summaries) are skipped
        let Some(rest) = line.strip_prefix("test ") else {
            continue;
        };
        // A line without the `name ... outcome` shape is skipped
        let Some((name, outcome)) = rest.rsplit_once(" ... ") else {
            continue;
        };
        // `ok`, `FAILED` and `ignored` (with an optional reason) are the outcomes of a finished test
        let status = match outcome.split(',').next().unwrap_or("").trim() {
            "ok" => Status::Pass,
            "FAILED" => Status::Fail,
            "ignored" => Status::Ignored,
            _ => continue,
        };
        found.push((name.trim().to_owned(), status));
    }
    found
}

/// The cells of a table row, trimmed.
fn cells(row: &str) -> Vec<String> {
    row.trim()
        .trim_matches('|')
        .split('|')
        .map(|c| c.trim().to_owned())
        .collect()
}

/// A table row from its cells.
fn row_of(cells: &[String]) -> String {
    // An empty cell is one space, so `| |` stays as the hand-written rows have it
    let body: String = cells
        .iter()
        .map(|c| {
            // An empty cell is one space, so `| |` keeps the hand-written look
            if c.is_empty() {
                " ".to_owned()
            } else {
                format!(" {c} ")
            }
        })
        .collect::<Vec<_>>()
        .join("|");
    format!("|{body}|")
}

/// Writes the results of one suite into its section: the OS column (`os_column` 3, 4 or 5) and "Last run".
/// A pure function of its inputs; hand-written columns (Test, Ids, Expectation) are never touched.
pub fn rewrite_report(
    report: &str,
    suite: &str,
    results: &[(String, Status)],
    os_column: usize,
    date: &str,
) -> String {
    let heading = format!("## {} ", suite.replace('_', "-"));
    let mut lines: Vec<String> = report.lines().map(str::to_owned).collect();
    // Without a section there is nothing to update
    let Some(start) = lines
        .iter()
        .position(|l| l.starts_with(&heading) || *l == heading.trim_end())
    else {
        // No section for the suite: the report stays as it is
        return report.to_owned();
    };
    let end = lines[start + 1..]
        .iter()
        .position(|l| l.starts_with("## "))
        .map_or(lines.len(), |i| start + 1 + i);
    // A result row is every table line after the two header lines
    let mut rows: Vec<Vec<String>> = lines[start..end]
        .iter()
        .filter(|l| l.starts_with('|'))
        .skip(2)
        .map(|l| cells(l))
        .collect();
    // The first real result replaces the "not ported" placeholder
    if !results.is_empty() {
        rows.retain(|r| r.first().map(String::as_str) != Some(PLACEHOLDER));
    }
    // Every result updates its row, or adds one
    for (name, status) in results {
        let at = rows
            .iter()
            .position(|r| r.first().is_some_and(|t| slug(t) == *name));
        // A test the report does not list yet gets a row named after it
        let index = at.unwrap_or_else(|| {
            let mut row = vec![name.replace('_', " "), String::new(), String::new()];
            row.extend([
                "not run".to_owned(),
                "not run".to_owned(),
                "not run".to_owned(),
                String::new(),
            ]);
            rows.push(row);
            rows.len() - 1
        });
        let row = &mut rows[index];
        // The row always has the seven columns
        row.resize(7, String::new());
        // An ignored test did not run, so it records no date
        match status {
            Status::Pass => {
                row[os_column] = "pass".to_owned();
                row[6] = date.to_owned();
            }
            Status::Fail => {
                row[os_column] = "fail".to_owned();
                row[6] = date.to_owned();
            }
            Status::Ignored => row[os_column] = "not run".to_owned(),
        }
    }
    // Rebuild the section: its heading and header lines stay, the rows are rewritten
    let head: Vec<String> = lines[start..end]
        .iter()
        .take_while(|l| !l.starts_with('|'))
        .cloned()
        .chain(
            lines[start..end]
                .iter()
                .filter(|l| l.starts_with('|'))
                .take(2)
                .cloned(),
        )
        .collect();
    let tail: Vec<String> = lines[start..end]
        .iter()
        .skip_while(|l| !l.starts_with('|'))
        .skip_while(|l| l.starts_with('|'))
        .cloned()
        .collect();
    let section: Vec<String> = head
        .into_iter()
        .chain(rows.iter().map(|r| row_of(r)))
        .chain(tail)
        .collect();
    lines.splice(start..end, section);
    let mut text = lines.join("\n");
    // The file ends with one newline, as it came
    if report.ends_with('\n') {
        text.push('\n');
    }
    text
}

/// The heading of the report section that holds the results of runs on the own host (plan v7 card C7-02, the host column).
const OWN_HEADING: &str = "## Own host runs  (`--host own`, plan v7 card C7-02)";

/// One result of a run on the own host: the suite, the test, how the UI stack lived and what the test did.
pub struct OwnResult {
    /// The suite file name.
    pub suite: String,
    /// The test name as libtest prints it.
    pub test: String,
    /// `kept up` (`SHAREX_E2E_UI=always`) or `lifecycle` (the real one).
    pub stack: &'static str,
    /// What the test did.
    pub status: Status,
}

/// Writes the results of a run on the own host into the last section of the report, which is added when it is missing. A row is
/// told apart by its suite, test and UI stack, so a result updates the row it made before; the eframe sections are never touched.
pub fn rewrite_own_host_section(report: &str, results: &[OwnResult], os_column: usize, date: &str) -> String {
    // The rows already there, and the report above the section
    let (above, mut rows) = match report.find(OWN_HEADING) {
        Some(at) => {
            let rows: Vec<Vec<String>> = report[at..]
                .lines()
                .filter(|l| l.starts_with('|'))
                .skip(2)
                .map(cells)
                .collect();
            (report[..at].trim_end().to_owned(), rows)
        }
        None => (report.trim_end().to_owned(), Vec::new()),
    };
    // Every result updates its row, or adds one
    for result in results {
        let test = result.test.replace('_', " ");
        let at = rows.iter().position(|r| {
            r.first().map(String::as_str) == Some(result.suite.as_str())
                && r.get(1).map(String::as_str) == Some(test.as_str())
                && r.get(2).map(String::as_str) == Some(result.stack)
        });
        // A result the section does not list yet gets a row
        let index = at.unwrap_or_else(|| {
            rows.push(vec![
                result.suite.clone(),
                test,
                result.stack.to_owned(),
                "not run".to_owned(),
                "not run".to_owned(),
                "not run".to_owned(),
                String::new(),
            ]);
            rows.len() - 1
        });
        let row = &mut rows[index];
        // An ignored test did not run, so it records no date
        match result.status {
            Status::Pass => {
                row[os_column] = "pass".to_owned();
                row[6] = date.to_owned();
            }
            Status::Fail => {
                row[os_column] = "fail".to_owned();
                row[6] = date.to_owned();
            }
            Status::Ignored => row[os_column] = "not run".to_owned(),
        }
    }
    // The same order every time, so a second run of the same results writes the same text
    rows.sort();
    let table: Vec<String> = rows.iter().map(|r| row_of(r)).collect();
    format!(
        "{above}\n\n{OWN_HEADING}\n\nResults of `cargo xtask e2e --host own`: the frame loop of this repository (`host-own`). *UI stack* \
         says whether the stack was kept up (`SHAREX_E2E_UI=always`, the default for a suite that is not about the lifecycle) or ran its \
         real lifecycle (`ui_lifecycle`, `flows_from_down`, or `--lifecycle`). The sections above are the eframe host and are not \
         touched by these runs.\n\n| Suite | Test | UI stack | macOS | Windows | Linux | Last run |\n|---|---|---|---|---|---|---|\n{}\n",
        table.join("\n")
    )
}

/// Days since 1970-01-01 as `YYYY-MM-DD` (Howard Hinnant's civil-from-days).
pub fn civil_date(days: u64) -> String {
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    // Year of era, then the day of the (March-based) year
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    // March-based years: January and February belong to the next civil year
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

/// Today (UTC) as `YYYY-MM-DD`.
fn today() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    civil_date(seconds / 86_400)
}

/// The report column of the running OS: 3 macOS, 4 Windows, 5 Linux.
fn os_column() -> (usize, &'static str) {
    // `consts::OS` names the three supported systems
    match std::env::consts::OS {
        "macos" => (3, "macos"),
        "windows" => (4, "windows"),
        _ => (5, "linux"),
    }
}

/// What the command line asked for.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// `--suite <name>` (repeatable); empty means every suite.
    pub suites: Vec<String>,
    /// `--visual`: only the `visual_*` suites.
    pub visual: bool,
    /// `--update-baselines`: visual baselines are rewritten (owner review required).
    pub update_baselines: bool,
    /// `--quiet`: run only the quiet-only cases, after the quiet check (row N-28).
    pub quiet: bool,
    /// `--host own`: build and run the app with the frame loop of this repository (`host-own`, plan v7 card K7-08) instead of
    /// eframe's.
    pub host_own: bool,
    /// `--lifecycle`: every suite runs with the real lifecycle of the UI stack (plan v7 card U7-02), not with the stack kept up.
    pub lifecycle: bool,
}

/// What `SHAREX_E2E_UI` is for `suite` (plan v7 card K7-09): on the own host the UI stack stays up (`always`) for every suite but
/// the ones about the lifecycle (`ui_lifecycle`, and `flows_from_down` of card I7-02), which run the real one, so the existing
/// cases keep their windows; eframe has no lifecycle.
pub fn ui_stack_mode(options: &Options, suite: &str) -> Option<&'static str> {
    // Only the own host has a stack that can go down, and only the lifecycle suite wants it to
    let about_the_lifecycle = matches!(suite, "ui_lifecycle" | "flows_from_down");
    (options.host_own && !options.lifecycle && !about_the_lifecycle).then_some("always")
}

/// The cargo features of the e2e app: the control channel, and the new frame loop when `--host own` asked for it.
pub fn cargo_features(options: &Options) -> &'static str {
    // One feature list per host
    if options.host_own { "e2e,host-own" } else { "e2e" }
}

/// Reads the arguments of `cargo xtask e2e`.
pub fn parse_args(args: &[String]) -> Result<Options, String> {
    let mut options = Options::default();
    let mut rest = args.iter();
    // Each flag is consumed in turn; `--suite` takes the next argument
    while let Some(arg) = rest.next() {
        // Each flag sets its field; `--suite` also takes a value
        match arg.as_str() {
            "--suite" => {
                let name = rest.next().ok_or("--suite needs a name")?;
                options.suites.push(name.replace('-', "_"));
            }
            "--visual" => options.visual = true,
            "--update-baselines" => options.update_baselines = true,
            "--quiet" => options.quiet = true,
            "--lifecycle" => options.lifecycle = true,
            "--host" => {
                let name = rest.next().ok_or("--host needs a name (eframe or own)")?;
                // Only the two frame loops there are
                options.host_own = match name.as_str() {
                    "own" => true,
                    "eframe" => false,
                    // Any other name is refused with the choices
                    other => return Err(format!("unknown host {other}: use eframe or own")),
                };
            }
            other => {
                // An unknown flag is an error with the usage line
                return Err(format!(
                    "unknown argument {other}\nusage: cargo xtask e2e [--suite <name>]... [--visual] [--update-baselines] [--quiet] [--host eframe|own] [--lifecycle]"
                ));
            }
        }
    }
    // Only the own host has a lifecycle to run
    if options.lifecycle && !options.host_own {
        return Err("--lifecycle needs --host own".to_owned());
    }
    Ok(options)
}

/// The suites to run out of the `available` ones.
pub fn select(options: &Options, available: &[String]) -> Result<Vec<String>, String> {
    // Named suites must exist
    for wanted in &options.suites {
        // A named suite that has no file is an error
        if !available.contains(wanted) {
            return Err(format!(
                "no suite `{wanted}` in {SUITES} (have: {})",
                available.join(", ")
            ));
        }
    }
    // The suites that have a quiet-only case
    let quiet_suites: Vec<&str> = QUIET_ONLY.iter().map(|(suite, _)| *suite).collect();
    // `--quiet` with a named suite that has none is an error, not an empty run
    if options.quiet {
        // Each named suite is looked up in the list
        for wanted in &options.suites {
            // A suite without a quiet-only case has nothing for `--quiet` to run
            if !quiet_suites.contains(&wanted.as_str()) {
                return Err(format!(
                    "suite `{wanted}` has no quiet-only case (quiet-only suites: {})",
                    quiet_suites.join(", ")
                ));
            }
        }
    }
    let chosen: Vec<String> = available
        .iter()
        .filter(|s| !options.quiet || quiet_suites.contains(&s.as_str()))
        .filter(|s| options.suites.is_empty() || options.suites.contains(s))
        .filter(|s| !options.visual || s.starts_with("visual_"))
        .cloned()
        .collect();
    // Running nothing is not a pass
    if chosen.is_empty() {
        return Err("no suite selected".to_owned());
    }
    Ok(chosen)
}

/// The names of the `[[test]]` targets of `manifest` whose file is in the suite folder, sorted.
/// Only these can run with `cargo test --test <name>`; the other files of the folder are helper modules.
pub fn declared_suites(manifest: &str) -> Result<Vec<String>, String> {
    let doc: toml::Table = manifest.parse().map_err(|e| format!("{MANIFEST}: {e}"))?;
    let mut names: Vec<String> = doc
        .get("test")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|target| {
            // A target without a name or a path is not a suite
            let name = target.get("name")?.as_str()?;
            let path = target.get("path")?.as_str()?;
            // Only the files of the suite folder are suites (`tests/e2e/x.rs` is in `apps/desktop/tests/e2e`)
            path.starts_with("tests/e2e/").then(|| name.to_owned())
        })
        .collect();
    names.sort();
    Ok(names)
}

/// The file stems of the folder's `*.rs` files, sorted.
fn suite_files() -> Result<Vec<String>, String> {
    let entries = std::fs::read_dir(SUITES).map_err(|e| format!("{SUITES}: {e}"))?;
    let mut names: Vec<String> = entries
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            // Only Rust files are candidates
            (path.extension().and_then(|x| x.to_str()) == Some("rs"))
                .then(|| path.file_stem().and_then(|s| s.to_str()).map(str::to_owned))
                .flatten()
        })
        .collect();
    names.sort();
    Ok(names)
}

/// The suites that can run: the `[[test]]` targets of the desktop manifest. A file of the folder that no target
/// names (`history_support`, `task_support`: modules the suites `mod`) is said once and never run, because
/// `cargo test --test <it>` can only answer "no test target named".
fn available_suites() -> Result<Vec<String>, String> {
    let manifest = std::fs::read_to_string(MANIFEST).map_err(|e| format!("{MANIFEST}: {e}"))?;
    let declared = declared_suites(&manifest)?;
    // Files without a target are listed so a forgotten `[[test]]` is not invisible
    let skipped: Vec<String> = suite_files()?
        .into_iter()
        .filter(|name| !declared.contains(name))
        .collect();
    // Say it only when there is something to say
    if !skipped.is_empty() {
        println!(
            "xtask e2e: not a [[test]] target of {MANIFEST}, not run: {}",
            skipped.join(", ")
        );
    }
    Ok(declared)
}

/// Whether the suite's file names the fake FFmpeg, so the run has to build it first.
fn needs_fake_ffmpeg(suite: &str) -> bool {
    // An unreadable file is not a reason to build anything; cargo reports it when it compiles the suite
    std::fs::read_to_string(format!("{SUITES}/{suite}.rs")).is_ok_and(|text| text.contains(FAKE_FFMPEG))
}

/// Stops every app a suite left behind (its sessions write their pid into `dir`).
fn stop_leftovers(dir: &Path) {
    // A file name that is not a pid is skipped
    let Ok(entries) = std::fs::read_dir(dir) else {
        // Skip it without stopping anything
        return;
    };
    // Each file is named `<pid>.pid`
    for entry in entries.flatten() {
        let pid = entry
            .path()
            .file_stem()
            .and_then(|s| s.to_str())
            .map(str::to_owned);
        // A file that is not a pid is skipped
        let Some(pid) = pid.filter(|p| p.chars().all(|c| c.is_ascii_digit())) else {
            continue;
        };
        // Windows has no `kill`
        let _ = if cfg!(windows) {
            Command::new("taskkill").args(["/PID", &pid, "/F"]).output()
        } else {
            Command::new("kill").arg(&pid).output()
        };
        let _ = std::fs::remove_file(entry.path());
    }
}

/// `cargo xtask e2e`.
pub fn run(args: &[String]) -> Result<(), String> {
    let options = parse_args(args)?;
    let suites = select(&options, &available_suites()?)?;
    // The cases of `--quiet` (a footprint, a latency, the spacing of frames) are judged with the load of the machine beside them,
    // recorded as information (revision 6 rule N1); a busy machine does not stop them
    if options.quiet {
        let uptime = Command::new("uptime")
            .output()
            .ok()
            .and_then(|o| String::from_utf8(o.stdout).ok())
            .map_or_else(|| "unknown".to_owned(), |t| t.trim().to_owned());
        crate::resource::quiet::record_load(&crate::resource::sample::MacSampler, "e2e --quiet", &uptime);
    }
    // 1. One e2e build; the profile keeps debug assertions (architect §18)
    let features = cargo_features(&options);
    println!("$ cargo build --profile e2e -p sharex-desktop --features {features}");
    let built = Command::new("cargo")
        .args([
            "build",
            "--profile",
            "e2e",
            "-p",
            "sharex-desktop",
            "--features",
            features,
        ])
        .status()
        .map_err(|e| format!("cannot start cargo: {e}"))?;
    // No app, no run
    if !built.success() {
        return Err("the e2e build failed".to_owned());
    }
    // 1b. The recording suites spawn the fake FFmpeg, which no cargo build makes: build it from its source
    if suites.iter().any(|suite| needs_fake_ffmpeg(suite)) {
        crate::fixtures::build_fake_ffmpeg(Path::new("."))?;
    }
    // Absolute, because the test process runs in the package folder
    let out: PathBuf = std::env::current_dir()
        .map_err(|e| e.to_string())?
        .join("target/e2e");
    let (column, os) = os_column();
    let (date, mut report) = (
        today(),
        std::fs::read_to_string(REPORT).map_err(|e| format!("{REPORT}: {e}"))?,
    );
    let mut all = Vec::new();
    // The results of a run on the own host, for the report section of that host
    let mut own_results: Vec<OwnResult> = Vec::new();
    let mut failed = Vec::new();
    // 2. One file at a time, because a file owns one app instance
    for suite in &suites {
        let pids = out.join("pids").join(suite);
        let _ = std::fs::remove_dir_all(&pids);
        let started = Instant::now();
        // The arguments after `--`: every case of the suite, or only its quiet-only cases
        let tail: Vec<String> = if options.quiet {
            quiet_run_args(suite)
        } else {
            vec!["--test-threads=1".to_owned()]
        };
        println!(
            "$ cargo test --profile e2e -p sharex-desktop --features {features} --test {suite} -- {}",
            tail.join(" ")
        );
        let mut command = Command::new("cargo");
        command
            .args([
                "test",
                "--profile",
                "e2e",
                "-p",
                "sharex-desktop",
                "--features",
                features,
                "--test",
                suite,
                "--",
            ])
            .args(&tail)
            .env("SHAREX_E2E_PID_DIR", &pids)
            .env("SHAREX_E2E_FAILURES", out.join("failures"));
        // Baselines are only rewritten when asked for
        if options.update_baselines {
            command.env("UPDATE_BASELINES", "all");
        }
        // The own host keeps its UI stack up for the suites that do not test the lifecycle
        if let Some(mode) = ui_stack_mode(&options, suite) {
            command.env("SHAREX_E2E_UI", mode);
        }
        let output = command.output().map_err(|e| format!("cannot start cargo: {e}"))?;
        stop_leftovers(&pids);
        let text = String::from_utf8_lossy(&output.stdout).into_owned();
        print!("{text}");
        eprint!("{}", String::from_utf8_lossy(&output.stderr));
        let results = parse_libtest(&text);
        // A suite that failed to build or crashed has no results but still fails the run
        if !output.status.success() {
            failed.push(suite.clone());
        }
        let millis = started.elapsed().as_millis();
        // Each suite runs, then its results go into the report
        for (name, status) in &results {
            all.push(json!({
                "suite": suite, "test": name, "os": os, "suite_ms": millis,
                "status": match status { Status::Pass => "pass", Status::Fail => "fail", Status::Ignored => "ignored" },
            }));
        }
        // 3. The report columns follow each suite as soon as it ends: the eframe sections for the default host, the own-host
        //    section for the other one
        if options.host_own {
            let stack = if options.lifecycle || matches!(suite.as_str(), "ui_lifecycle" | "flows_from_down") {
                "lifecycle"
            } else {
                "kept up"
            };
            own_results.extend(results.iter().map(|(test, status)| OwnResult {
                suite: suite.clone(),
                test: test.clone(),
                stack,
                status: *status,
            }));
        } else {
            report = rewrite_report(&report, suite, &results, column, &date);
        }
    }
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    std::fs::write(
        out.join("results.json"),
        serde_json::to_string_pretty(&all).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    // A run on the own host writes its own section, so it never overwrites the eframe rows
    if options.host_own {
        report = rewrite_own_host_section(&report, &own_results, column, &date);
        std::fs::write(REPORT, report).map_err(|e| e.to_string())?;
        println!(
            "xtask e2e: {} suite(s), {} result(s) on host own, report {REPORT} updated (section `Own host runs`)",
            suites.len(),
            all.len()
        );
    } else {
        std::fs::write(REPORT, report).map_err(|e| e.to_string())?;
        println!(
            "xtask e2e: {} suite(s), {} result(s), report {REPORT} updated",
            suites.len(),
            all.len()
        );
    }
    // 4. Any failing suite fails the command, after the report and results are written
    if failed.is_empty() {
        Ok(())
    } else {
        Err(format!("failing suite(s): {}", failed.join(", ")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPORT_TEXT: &str = "# Report\n\n## harness  (Rust: x · card R5-16)\n\n| Test | Ids | Expectation | macOS | Windows | Linux | Last run |\n|---|---|---|---|---|---|---|\n| reset() empties the clipboard | F-APP-01 | empty | not run | not run | not run | |\n| (not ported) | | | not ported | not ported | not ported | |\n\n## other  (Rust: y)\n\n| Test | Ids | Expectation | macOS | Windows | Linux | Last run |\n|---|---|---|---|---|---|---|\n| (not ported) | | | not ported | not ported | not ported | |\n";

    #[test]
    fn slug_matches_a_title_to_its_rust_name() {
        assert_eq!(
            slug("reset() empties the clipboard and the logs"),
            "reset_empties_the_clipboard_and_the_logs"
        );
        assert_eq!(slug("  --A  b--"), "a_b");
    }

    #[test]
    fn libtest_lines_become_statuses() {
        let output = "running 4 tests\ntest a ... ok\ntest b ... FAILED\ntest c ... ignored, needs the fake\ntest d ... bench: 1 ns/iter\n\ntest result: FAILED. 1 passed\n";
        assert_eq!(
            parse_libtest(output),
            vec![
                ("a".to_owned(), Status::Pass),
                ("b".to_owned(), Status::Fail),
                ("c".to_owned(), Status::Ignored)
            ]
        );
    }

    #[test]
    fn rewrite_sets_the_os_column_and_date_of_a_known_row() {
        let results = vec![("reset_empties_the_clipboard".to_owned(), Status::Pass)];
        let text = rewrite_report(REPORT_TEXT, "harness", &results, 3, "2026-11-27");
        // The row keeps its hand-written cells; the placeholder goes; the other section is untouched
        assert!(text.contains(
            "| reset() empties the clipboard | F-APP-01 | empty | pass | not run | not run | 2026-11-27 |"
        ));
        assert!(!text.contains("## harness  (Rust: x · card R5-16)\n\n| Test | Ids | Expectation | macOS | Windows | Linux | Last run |\n|---|---|---|---|---|---|---|\n| reset() empties the clipboard | F-APP-01 | empty | pass | not run | not run | 2026-11-27 |\n| (not ported)"));
        assert!(text.contains("## other  (Rust: y)"));
        assert_eq!(text.matches("(not ported)").count(), 1);
    }

    #[test]
    fn rewrite_adds_unknown_tests_and_is_idempotent() {
        let results = vec![
            ("brand_new_test".to_owned(), Status::Fail),
            ("ignored_one".to_owned(), Status::Ignored),
        ];
        let once = rewrite_report(REPORT_TEXT, "harness", &results, 4, "2026-11-27");
        assert!(once.contains("| brand new test | | | not run | fail | not run | 2026-11-27 |"));
        // An ignored test records "not run" and no date
        assert!(once.contains("| ignored one | | | not run | not run | not run | |"));
        assert_eq!(rewrite_report(&once, "harness", &results, 4, "2026-11-27"), once);
    }

    /// Covers: plan v7 card C7-02: the results of runs on the own host go into their own section with a "UI stack" column; the eframe
    /// rows are not touched, a second run updates the row it made instead of adding one, and a row is told apart by its UI stack.
    #[test]
    fn the_own_host_results_get_their_own_section() {
        let first = vec![OwnResult {
            suite: "ui_lifecycle".to_owned(),
            test: "a_recording_keeps_the_ui_up".to_owned(),
            stack: "lifecycle",
            status: Status::Pass,
        }];
        let once = rewrite_own_host_section(REPORT_TEXT, &first, 3, "2026-12-23");
        // The section is added at the end, the other sections stay as they were
        assert!(once.starts_with(REPORT_TEXT.trim_end()));
        assert!(once.contains(OWN_HEADING));
        assert!(once.contains("| ui_lifecycle | a recording keeps the ui up | lifecycle | pass | not run | not run | 2026-12-23 |"));
        // The same test again, now failing, updates its row; the same name with the stack kept up is another row
        let second = vec![
            OwnResult {
                status: Status::Fail,
                ..OwnResult {
                    suite: "ui_lifecycle".to_owned(),
                    test: "a_recording_keeps_the_ui_up".to_owned(),
                    stack: "lifecycle",
                    status: Status::Pass,
                }
            },
            OwnResult {
                suite: "ui_lifecycle".to_owned(),
                test: "a_recording_keeps_the_ui_up".to_owned(),
                stack: "kept up",
                status: Status::Pass,
            },
        ];
        let twice = rewrite_own_host_section(&once, &second, 3, "2026-12-24");
        assert!(twice.contains("| ui_lifecycle | a recording keeps the ui up | lifecycle | fail | not run | not run | 2026-12-24 |"));
        assert!(twice.contains(
            "| ui_lifecycle | a recording keeps the ui up | kept up | pass | not run | not run | 2026-12-24 |"
        ));
        assert_eq!(twice.matches(OWN_HEADING).count(), 1);
        // Running the same results again changes nothing
        assert_eq!(rewrite_own_host_section(&twice, &second, 3, "2026-12-24"), twice);
    }

    #[test]
    fn rewrite_ignores_a_suite_without_a_section() {
        let results = vec![("x".to_owned(), Status::Pass)];
        assert_eq!(
            rewrite_report(REPORT_TEXT, "missing", &results, 3, "d"),
            REPORT_TEXT
        );
    }

    #[test]
    fn civil_date_converts_days() {
        assert_eq!(civil_date(0), "1970-01-01");
        assert_eq!(civil_date(19_782), "2024-02-29");
        assert_eq!(civil_date(20_783), "2026-11-26");
    }

    /// Covers: plan v7 card K7-08 step d: `--host own` builds the app with the frame loop of this repository (`host-own`);
    /// `--host eframe` is the default; any other host, or no name, is an error.
    #[test]
    fn the_host_flag_picks_the_frame_loop() {
        let parse = |args: &[&str]| parse_args(&args.iter().map(|a| (*a).to_owned()).collect::<Vec<_>>());
        // The default is eframe's loop, with the plain e2e feature
        assert!(!parse(&[]).unwrap().host_own);
        assert_eq!(cargo_features(&parse(&[]).unwrap()), "e2e");
        // `--host own` asks for the new loop
        let own = parse(&["--host", "own", "--suite", "app_lifecycle"]).unwrap();
        assert!(own.host_own);
        assert_eq!(cargo_features(&own), "e2e,host-own");
        // `--host eframe` is the default said out loud
        assert!(!parse(&["--host", "eframe"]).unwrap().host_own);
        // A host nobody knows, or none, is refused
        assert!(parse(&["--host", "gtk"]).is_err());
        assert!(parse(&["--host"]).is_err());
    }

    /// Covers: plan v7 card K7-09 (v6 B5): on the own host every suite but the lifecycle's runs with `SHAREX_E2E_UI=always`, so
    /// the UI stack stays Up and every existing case keeps its windows; `ui_lifecycle` runs the real lifecycle; eframe has none.
    #[test]
    fn only_the_lifecycle_suite_lets_the_ui_stack_go_down() {
        let own = parse_args(&["--host".to_owned(), "own".to_owned()]).unwrap();
        let eframe = parse_args(&[]).unwrap();
        // The own host keeps the stack up for the suites that do not test the lifecycle
        assert_eq!(ui_stack_mode(&own, "app_lifecycle"), Some("always"));
        assert_eq!(ui_stack_mode(&own, "capture_overlay"), Some("always"));
        // The lifecycle suite runs the real lifecycle
        assert_eq!(ui_stack_mode(&own, "ui_lifecycle"), None);
        // The flows that cross a teardown (plan v7 card I7-02) need the real lifecycle too
        assert_eq!(ui_stack_mode(&own, "flows_from_down"), None);
        // eframe has no lifecycle to switch
        assert_eq!(ui_stack_mode(&eframe, "app_lifecycle"), None);
    }

    /// Covers: plan v7 card U7-02 (v6 B5): `--lifecycle` runs every suite with the real lifecycle of the UI stack (no
    /// `SHAREX_E2E_UI=always`), to see what each flow does from Down; it needs the own host, which is the one that has one.
    #[test]
    fn the_lifecycle_flag_lets_every_suite_run_from_down() {
        let parse = |args: &[&str]| parse_args(&args.iter().map(|a| (*a).to_owned()).collect::<Vec<_>>());
        // With the flag, a suite that is not about the lifecycle runs it too
        let real = parse(&["--host", "own", "--lifecycle"]).unwrap();
        assert_eq!(ui_stack_mode(&real, "capture_hotkey"), None);
        // Without it the stack stays up for such a suite
        let kept = parse(&["--host", "own"]).unwrap();
        assert_eq!(ui_stack_mode(&kept, "capture_hotkey"), Some("always"));
        // The eframe host has no lifecycle to ask for
        assert!(parse(&["--lifecycle"]).is_err());
    }

    #[test]
    fn arguments_and_selection() {
        let args: Vec<String> = ["--suite", "capture-kinds", "--visual"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        let options = parse_args(&args).unwrap();
        assert_eq!(options.suites, vec!["capture_kinds"]);
        assert!(options.visual);
        assert!(parse_args(&["--bogus".to_owned()]).is_err());
        assert!(parse_args(&["--suite".to_owned()]).is_err());
        let available = vec!["harness".to_owned(), "visual_x".to_owned()];
        assert_eq!(select(&Options::default(), &available).unwrap(), available);
        assert_eq!(
            select(
                &Options {
                    visual: true,
                    ..Options::default()
                },
                &available
            )
            .unwrap(),
            vec!["visual_x"]
        );
        // An unknown suite and an empty selection are errors
        assert!(
            select(
                &Options {
                    suites: vec!["nope".to_owned()],
                    ..Options::default()
                },
                &available
            )
            .is_err()
        );
        assert!(select(&Options::default(), &[]).is_err());
    }

    /// Covers: row N-28: `--quiet` selects only the suites that have quiet-only cases; a named suite without one is refused
    #[test]
    fn the_quiet_flag_selects_only_suites_that_have_quiet_only_cases() {
        let available: Vec<String> = ["app_lifecycle", "capture_overlay", "idle_frames", "idle_release"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        let options = parse_args(&["--quiet".to_owned()]).unwrap();
        assert!(options.quiet);
        // The three suites with quiet-only cases, in the order of the available list (of `idle_frames` only the toast fade
        // stays: it judges milliseconds; its frame counters do not depend on the load, so revision 6 rule N1 took their mark away)
        assert_eq!(
            select(&options, &available).unwrap(),
            vec!["capture_overlay", "idle_frames", "idle_release"]
        );
        // A suite that has none is an error naming the reason, not a silent empty run
        let named = parse_args(&[
            "--quiet".to_owned(),
            "--suite".to_owned(),
            "app_lifecycle".to_owned(),
        ])
        .unwrap();
        let message = select(&named, &available).unwrap_err();
        assert!(message.contains("quiet-only"), "{message}");
    }

    /// Covers: row N-28: a quiet run asks libtest for exactly the ignored quiet cases of the suite and nothing else
    #[test]
    fn a_quiet_run_asks_libtest_for_exactly_the_ignored_quiet_cases_of_the_suite() {
        assert_eq!(
            quiet_run_args("idle_release"),
            vec![
                "--ignored",
                "--exact",
                "thirty_five_captures_grow_the_footprint_by_at_most_20_mb",
                "five_editor_sessions_grow_the_footprint_by_at_most_5_mb",
                "an_idle_app_returns_to_its_start_footprint_and_draws_no_frame",
                "--test-threads=1"
            ]
        );
        // A suite without quiet-only cases has nothing to run
        assert!(quiet_run_args("app_lifecycle").is_empty());
    }

    /// Covers: row N-28: the list and the sources cannot drift: every listed case is `#[ignore]`d with the command that runs it,
    /// and no other case carries the quiet-only mark
    #[test]
    fn the_quiet_only_list_matches_the_ignored_cases_in_the_sources() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../apps/desktop/tests/e2e");
        let mut found: Vec<(String, String)> = Vec::new();
        // Every suite file of the folder is scanned
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            // Only the Rust files are suites or helpers
            if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                continue;
            }
            let suite = path.file_stem().unwrap().to_string_lossy().into_owned();
            let text = std::fs::read_to_string(&path).unwrap();
            let lines: Vec<&str> = text.lines().collect();
            // The mark is an `#[ignore = "quiet environment only ..."]` line above the function
            for (at, line) in lines.iter().enumerate() {
                // Any other attribute or line is not the mark
                if !line
                    .trim_start()
                    .starts_with("#[ignore = \"quiet environment only")
                {
                    continue;
                }
                // The reason names the command that runs the case
                let command = format!("cargo xtask e2e --quiet --suite {suite}");
                assert!(
                    line.contains(&command),
                    "{suite}: the reason lacks `{command}`: {line}"
                );
                // The function is the next `fn` line
                let name = lines[at + 1..]
                    .iter()
                    .find_map(|l| l.trim_start().strip_prefix("fn "))
                    .and_then(|rest| rest.split('(').next())
                    .unwrap();
                found.push((suite.clone(), name.to_owned()));
            }
        }
        found.sort();
        let mut listed: Vec<(String, String)> = QUIET_ONLY
            .iter()
            .map(|(suite, name)| ((*suite).to_owned(), (*name).to_owned()))
            .collect();
        listed.sort();
        // Same cases both ways
        assert_eq!(found, listed);
    }
}
