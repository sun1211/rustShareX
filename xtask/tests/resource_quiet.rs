//! Row N-27 (owner answer S5): `cargo xtask resource` refuses to measure on a machine that is not quiet, and says so.
//!
//! These cases run the real `xtask` binary against a real busy process (`yes` writing to /dev/null uses one whole core), so
//! nothing is mocked. Run: `cargo test -p xtask --test resource_quiet`.
// A case that cannot continue panics with its reason, as the other test files of this package do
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

/// Covers: [PROC1] row N-27: a measuring scenario on a busy machine is NOT VERIFIED, exits with 3 and writes nothing
#[test]
fn a_measuring_scenario_on_a_busy_machine_is_not_verified_and_exits_with_3() {
    let out = out_dir("busy");
    let busy = busy_process();
    // `--bin /bin/ls` is a file that exists, so the binary check passes and only the quiet check can stop the run
    let result = run_xtask(
        &[
            "resource",
            "--scenario",
            "idle-real",
            "--bin",
            "/bin/ls",
            "--out",
            &out.to_string_lossy(),
        ],
        None,
    );
    drop(busy);
    let stderr = String::from_utf8_lossy(&result.stderr);
    // Exit code 3 is "not verified": not a pass (0) and not a broken gate (1)
    assert_eq!(result.status.code(), Some(3), "{stderr}");
    assert!(stderr.contains("NOT VERIFIED"), "{stderr}");
    // The busy process is named, with its command
    assert!(stderr.contains("yes"), "{stderr}");
    // The command for a quiet run is the one that was typed
    assert!(
        stderr.contains("cargo xtask resource --scenario idle-real"),
        "{stderr}"
    );
    // Nothing was measured, so nothing was written
    assert!(!out.exists(), "a results folder was written: {}", out.display());
}

/// Covers: [PROC1] row N-27: `size` reads a file, so a busy machine does not stop it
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

/// Covers: [PROC1] row N-27: `--quiet-check` only reads the machine: with a busy process it names it and exits with 3
#[test]
fn the_quiet_check_flag_names_the_busy_process_and_exits_with_3() {
    let busy = busy_process();
    // No scenario, no binary: the flag reads the machine and measures nothing
    let result = run_xtask(&["resource", "--quiet-check"], None);
    drop(busy);
    let stderr = String::from_utf8_lossy(&result.stderr);
    // Exit code 3 is NOT VERIFIED, as for a scenario
    assert_eq!(result.status.code(), Some(3), "{stderr}");
    assert!(stderr.contains("NOT VERIFIED"), "{stderr}");
    // The busy process is named with its command
    assert!(stderr.contains("yes"), "{stderr}");
}

/// Covers: [PROC1] row N-28: `e2e --quiet` on a busy machine is NOT VERIFIED, exits with 3 and builds nothing
#[test]
fn an_e2e_quiet_run_on_a_busy_machine_is_not_verified_and_builds_nothing() {
    let busy = busy_process();
    // The suites are found from the repository root, which is the folder above the xtask package
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let result = run_xtask(&["e2e", "--quiet", "--suite", "idle_release"], Some(&root));
    drop(busy);
    let stdout = String::from_utf8_lossy(&result.stdout);
    let stderr = String::from_utf8_lossy(&result.stderr);
    // Exit code 3 and the command to run in a quiet environment
    assert_eq!(result.status.code(), Some(3), "{stderr}");
    assert!(stderr.contains("NOT VERIFIED"), "{stderr}");
    assert!(
        stderr.contains("cargo xtask e2e --quiet --suite idle_release"),
        "{stderr}"
    );
    // The check comes before the build: no cargo command was printed
    assert!(!stdout.contains("$ cargo build"), "{stdout}");
}
