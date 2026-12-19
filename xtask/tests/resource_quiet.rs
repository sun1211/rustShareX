//! Row N-27 (owner answer S5): `cargo xtask resource` refuses to measure on a machine that is not quiet, and says so.
//!
//! These cases run the real `xtask` binary against a real busy process (`yes` writing to /dev/null uses one whole core), so
//! nothing is mocked. Run: `cargo test -p xtask --test resource_quiet`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

/// A process that keeps one core busy until it is killed.
fn busy_process() -> Child {
    // `yes` prints "y" forever; its output goes nowhere
    Command::new("yes")
        .stdout(Stdio::null())
        .spawn()
        .expect("`yes` starts")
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
    let mut busy = busy_process();
    // `--bin /bin/ls` is a file that exists, so the binary check passes and only the quiet check can stop the run
    let result = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["resource", "--scenario", "idle-real", "--bin", "/bin/ls", "--out"])
        .arg(&out)
        .output()
        .expect("xtask runs");
    busy.kill().unwrap();
    busy.wait().unwrap();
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
    let mut busy = busy_process();
    // Any existing file has a size; /bin/ls is small, so the two compressions are quick
    let result = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["resource", "--scenario", "size", "--bin", "/bin/ls", "--out"])
        .arg(&out)
        .output()
        .expect("xtask runs");
    busy.kill().unwrap();
    busy.wait().unwrap();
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
    let mut busy = busy_process();
    // No scenario, no binary: the flag reads the machine and measures nothing
    let result = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["resource", "--quiet-check"])
        .output()
        .expect("xtask runs");
    busy.kill().unwrap();
    busy.wait().unwrap();
    let stderr = String::from_utf8_lossy(&result.stderr);
    // Exit code 3 is NOT VERIFIED, as for a scenario
    assert_eq!(result.status.code(), Some(3), "{stderr}");
    assert!(stderr.contains("NOT VERIFIED"), "{stderr}");
    // The busy process is named with its command
    assert!(stderr.contains("yes"), "{stderr}");
}
