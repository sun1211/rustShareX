//! The command line as a user runs it: the built binary, its output and exit codes.
//! Ported from: `$TS` `apps/cli/test/commands.test.ts` (`[F-CLI] framework`, `config path`).
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::process::{Command, Output};

/// Runs the built binary with `args` and a personal-folder override.
fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_sharex-cli"))
        .args(args)
        .env("SHAREX_PERSONAL_FOLDER", "/tmp/sharex-cli-test/ShareX")
        .output()
        .expect("the binary starts")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Covers: [F-CLI] help lists the commands, no command is a usage error, an unknown command exits 2.
#[test]
fn help_and_unknown_command() {
    // Help succeeds and shows the usage line.
    let help = run(&["help"]);
    assert_eq!(help.status.code(), Some(0));
    assert!(text(&help.stdout).contains("Usage: sharex <command>"));
    assert_eq!(run(&[]).status.code(), Some(2));
    let unknown = run(&["nope"]);
    assert_eq!(unknown.status.code(), Some(2));
    assert!(text(&unknown.stderr).contains("Unknown command: nope"));
}

/// Covers: [F-CLI] an unknown flag is a usage error that prints the command's usage.
#[test]
fn unknown_command_flag_exits_2() {
    let bad = run(&["commands", "--bogus"]);
    assert_eq!(bad.status.code(), Some(2));
    assert!(text(&bad.stderr).contains("Usage: sharex commands"));
}

/// Covers: [F-CLI] `commands` prints one id per line, sorted, and `--json` lists the same ids.
#[test]
fn commands_lists_every_command() {
    // Plain output: one id per line.
    let plain = run(&["commands"]);
    assert_eq!(plain.status.code(), Some(0));
    let lines: Vec<String> = text(&plain.stdout).lines().map(str::to_owned).collect();
    assert!(
        lines.len() > 50,
        "the full catalog registers many commands, got {}",
        lines.len()
    );
    assert!(lines.iter().any(|l| l == "jobs.status"));
    let mut sorted = lines.clone();
    sorted.sort();
    assert_eq!(lines, sorted, "ids are in id order");
    let json: serde_json::Value = serde_json::from_slice(&run(&["commands", "--json"]).stdout).expect("json");
    assert_eq!(json.as_array().map(Vec::len), Some(lines.len()));
}

/// Covers: [F-CLI] `inspect` prints a JSON document of the state.
#[test]
fn inspect_prints_state_json() {
    let out = run(&["inspect"]);
    assert_eq!(out.status.code(), Some(0));
    let doc: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json");
    assert!(doc.is_object(), "state.inspect is an object: {doc}");
}

/// Covers: [F-SET] `config path` prints the personal folder; `--json` adds whether it exists.
#[test]
fn config_path_prints_the_personal_folder() {
    let plain = run(&["config", "path"]);
    assert_eq!(text(&plain.stdout), "/tmp/sharex-cli-test/ShareX\n");
    let json: serde_json::Value =
        serde_json::from_slice(&run(&["config", "path", "--json"]).stdout).expect("json");
    assert_eq!(json["personalFolder"], "/tmp/sharex-cli-test/ShareX");
    assert!(json["exists"].is_boolean());
    // Anything but `path` is a usage error.
    assert_eq!(run(&["config"]).status.code(), Some(2));
}
