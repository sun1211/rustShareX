//! Rule N1 (owner instruction of 2026-12-20, replacing row N-27 / answer S5): `cargo xtask resource` does not refuse to measure on
//! a machine that is not quiet; it records the load beside the numbers.
//!
//! These cases run the real `xtask` binary against a real busy process (`yes` writing to /dev/null uses one whole core), so
//! nothing is mocked. Run: `cargo test -p xtask --test resource_quiet`.
// A case that cannot continue panics with its reason, as the other test files of this package do
// The cases use process groups, `yes` and shell scripts, which Windows does not have
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

/// A process that keeps one core busy and is stopped when the guard is dropped, also when an assertion panics first.
struct BusyGuard(Child);

impl Drop for BusyGuard {
    fn drop(&mut self) {
        // A leaked busy process would keep the owner's machine "not quiet" and burn a core
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Starts a process that keeps one core busy until the guard is dropped.
fn busy_process() -> BusyGuard {
    // `yes` prints "y" forever; its output goes nowhere
    BusyGuard(
        Command::new("yes")
            .stdout(Stdio::null())
            .spawn()
            .expect("`yes` starts"),
    )
}

/// How long a case waits for xtask to answer: the refusal comes within seconds, anything longer ran past the quiet check.
const ANSWER_WITHIN: Duration = Duration::from_secs(60);

/// Runs the real xtask binary with `args` (from `dir` when given) and returns its output; one that does not finish within
/// `ANSWER_WITHIN` is stopped together with everything it started (its own process group) and fails the case.
fn run_xtask(args: &[&str], dir: Option<&Path>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_xtask"));
    command
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        // Its own process group, so one `kill` reaches the cargo and the app it may start
        .process_group(0);
    // Some commands find their files from the repository root
    if let Some(dir) = dir {
        command.current_dir(dir);
    }
    let mut child = command.spawn().expect("xtask starts");
    let started = Instant::now();
    // Poll until it exits or the time is up
    loop {
        // An exit is the normal end
        if child.try_wait().expect("xtask can be polled").is_some() {
            return child.wait_with_output().expect("xtask output");
        }
        // Too long: it went past the quiet check, so stop the whole group before failing the case
        if started.elapsed() > ANSWER_WITHIN {
            let group = format!("-{}", child.id());
            let _ = Command::new("kill").args(["-KILL", &group]).status();
            let _ = child.wait();
            panic!("xtask {args:?} did not answer within {ANSWER_WITHIN:?}: it ran past the quiet check");
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// A folder of its own for the results of one case.
fn out_dir(case: &str) -> PathBuf {
    // The process id keeps two test runs apart
    let dir = std::env::temp_dir().join(format!("sx-n27-{case}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// Covers: [PROC1] rule N1: a measuring scenario on a busy machine is not refused: it starts the run and prints the load with
/// the busy process named (here the app is `/usr/bin/true`, which ends at once, so the run fails later and for its own reason)
// The harness names the busy process with the `top` of macOS
#[cfg(not(target_os = "linux"))]
#[test]
fn a_measuring_scenario_on_a_busy_machine_starts_and_prints_the_load() {
    let out = out_dir("busy");
    let busy = busy_process();
    let result = run_xtask(
        &[
            "resource",
            "--scenario",
            "idle-real",
            "--bin",
            "/usr/bin/true",
            "--out",
            &out.to_string_lossy(),
            // D-03 (plan v7) makes the harness look for 30 s and wait 10 minutes between tries; this case is about what is
            // printed and not refused, so it asks for one short look (the assertions below are those of rule N1, unchanged)
            "--quiet-wait",
            "0",
            "--quiet-window",
            "3",
        ],
        None,
    );
    drop(busy);
    let stdout = String::from_utf8_lossy(&result.stdout);
    let stderr = String::from_utf8_lossy(&result.stderr);
    // The old verdict is gone: not exit code 3, no NOT VERIFIED
    assert_ne!(result.status.code(), Some(3), "{stdout}{stderr}");
    assert!(!stderr.contains("NOT VERIFIED"), "{stderr}");
    // The load line comes first, with the busy process named
    assert!(stdout.contains("load: "), "{stdout}");
    assert!(stdout.contains("yes"), "the busy process is not named: {stdout}");
    let _ = std::fs::remove_dir_all(&out);
}

/// Covers: [PROC1] rule N1: `size` reads a file, so a busy machine neither stops it nor adds a load to it
#[test]
fn the_size_scenario_runs_on_a_busy_machine() {
    let out = out_dir("size");
    let busy = busy_process();
    // Any existing file has a size; /bin/ls is small, so the two compressions are quick
    let result = run_xtask(
        &[
            "resource",
            "--scenario",
            "size",
            "--bin",
            "/bin/ls",
            "--out",
            &out.to_string_lossy(),
        ],
        None,
    );
    drop(busy);
    let stderr = String::from_utf8_lossy(&result.stderr);
    // The run is not refused and writes its results file
    assert_eq!(result.status.code(), Some(0), "{stderr}");
    assert!(!stderr.contains("NOT VERIFIED"), "{stderr}");
    assert!(
        out.join("size.json").is_file(),
        "no size.json in {}",
        out.display()
    );
    // Clean up
    let _ = std::fs::remove_dir_all(&out);
}

/// Covers: [PROC1] rule N1: `--quiet-check` only reads the machine: with a busy process it names it and still exits with 0
// The harness names the busy process with the `top` of macOS
#[cfg(not(target_os = "linux"))]
#[test]
fn the_quiet_check_flag_names_the_busy_process_and_exits_with_0() {
    let busy = busy_process();
    // No scenario, no binary: the flag reads the machine and measures nothing
    let result = run_xtask(&["resource", "--quiet-check"], None);
    drop(busy);
    let stdout = String::from_utf8_lossy(&result.stdout);
    let stderr = String::from_utf8_lossy(&result.stderr);
    // The load is information: nothing is refused
    assert_eq!(result.status.code(), Some(0), "{stdout}{stderr}");
    assert!(!stderr.contains("NOT VERIFIED"), "{stderr}");
    // The busy process is named with its command
    assert!(stdout.contains("yes"), "{stdout}");
}

/// Covers: [P7-02] D-03 on the real binary: with a process that keeps a core busy the harness looks three times, waits between
/// the tries, then measures anyway; the results file says `quiet: false` after 3 tries, the finished run is in the `.jsonl` as
/// well as in the summary, and `--check` marks the verdict of that run `loaded`
#[test]
fn a_busy_machine_is_waited_for_then_measured_and_the_check_says_loaded() {
    use std::os::unix::fs::PermissionsExt;
    let out = out_dir("loaded");
    let script = out.with_extension("app.sh");
    // An "app" that stays alive until the harness stops it
    std::fs::create_dir_all(script.parent().unwrap()).unwrap();
    std::fs::write(&script, "#!/bin/sh\nexec sleep 30\n").unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let busy = busy_process();
    let result = run_xtask(
        &[
            "resource",
            "--scenario",
            "start-silent",
            "--runs",
            "1",
            "--bin",
            &script.to_string_lossy(),
            "--out",
            &out.to_string_lossy(),
            "--quiet-wait",
            "1",
            "--quiet-window",
            "1",
        ],
        None,
    );
    let stdout = String::from_utf8_lossy(&result.stdout);
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert_eq!(result.status.code(), Some(0), "{stdout}{stderr}");
    // The three tries are on the console, the last one says the run is taken anyway
    assert!(stdout.contains("try 3 of 3"), "{stdout}");
    // The results file: loaded, three tries, and the run in the `.jsonl` too
    let summary: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("start-silent.json")).unwrap()).unwrap();
    assert_eq!(summary["load"]["quiet"], false, "{summary}");
    assert_eq!(summary["load"]["tries"], 3, "{summary}");
    let kept = std::fs::read_to_string(out.join("start-silent.jsonl")).unwrap();
    assert_eq!(kept.lines().count(), 1, "{kept}");
    // `--check` on that folder: the T3f row (start CPU, measured) carries the mark
    let budget = format!("{}/budgets/resource.toml", env!("CARGO_MANIFEST_DIR"));
    let check = run_xtask(
        &[
            "resource",
            "--check",
            "--budget",
            &budget,
            "--out",
            &out.to_string_lossy(),
        ],
        None,
    );
    drop(busy);
    let lines = String::from_utf8_lossy(&check.stdout);
    let t3f = lines.lines().find(|l| l.contains("T3f")).unwrap_or_default();
    assert!(t3f.contains("loaded"), "{lines}");
    let _ = std::fs::remove_dir_all(&out);
    let _ = std::fs::remove_file(&script);
}
