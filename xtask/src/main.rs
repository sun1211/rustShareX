//! `cargo xtask <check>`: the repository's task runner (convention §2).
//!
//! Original: none. Ported from: `$TS tools/` (the Node check scripts), card by card (R0-03..R0-06).
// xtask is the one place that may print and, in tests, unwrap (convention §7).
#![forbid(unsafe_code)]
#![allow(clippy::print_stdout, clippy::print_stderr)]

mod budget;
mod comments;
mod fixtures;
mod gen_config;
mod i18n;
mod orig_check;
mod port_count;
mod status;
mod structure;
mod trace;
mod ui_rule;

use std::process::{Command, ExitCode};

/// A sub-command that is not implemented yet: its name and the card that makes it real.
const STUBS: &[(&str, &str)] = &[("i18n-import", "R9-08"), ("gen-theme", "R5-05"), ("e2e", "R5-07")];

/// Checks `ci` runs after fmt and clippy and before the tests, in the order of plan README §8.
const CI_CHECKS: &[&str] = &[
    "orig-check",
    "layers",
    "boundaries",
    "contracts",
    "duplicates",
    "comments",
    "ui-rule",
    "i18n",
    "deny",
];

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // No sub-command: show the list instead of failing silently
    let Some((command, rest)) = args.split_first() else {
        // No sub-command: show the list instead of failing silently.
        eprintln!("usage: cargo xtask <command>\n{}", command_list());
        // Exit code 2 is the conventional usage error
        return ExitCode::from(2);
    };
    // Run the sub-command; an `Err` becomes a message on stderr and a failing exit code
    match run(command, rest) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("xtask {command}: {message}");
            // The Claude Code hook feeds stderr back to the agent only on exit code 2.
            if command == "comments" && rest.iter().any(|arg| arg == "--hook") {
                return ExitCode::from(2);
            }
            ExitCode::FAILURE
        }
    }
}

/// Dispatches one sub-command; `Err` carries the message printed to stderr (exit code 1).
fn run(command: &str, rest: &[String]) -> Result<(), String> {
    // Real commands first; every other known name is a stub until its card lands (plan README §8)
    match command {
        "budget" => budget::run(rest),
        "ci" => ci(),
        "comments" => comments::run(rest),
        "i18n" => i18n::run(rest),
        "orig-check" => orig_check::run(rest),
        "ui-rule" => ui_rule::run(rest),
        "layers" => structure::layers(rest),
        "boundaries" => structure::boundaries(rest),
        "contracts" => structure::contracts(rest),
        "duplicates" => structure::duplicates(rest),
        "deny" => structure::deny(rest),
        "trace" => trace::run(rest),
        "status" => status::run(rest),
        "fixtures" => fixtures::run(rest),
        "gen-config" => gen_config::run(rest),
        "port-count" => port_count::run(rest),
        // Every other known name is a stub until its card lands (plan README §8).
        other => match STUBS.iter().find(|(name, _)| *name == other) {
            Some((name, card)) => {
                println!("xtask {name}: not implemented (card {card})");
                Ok(())
            }
            None => Err(format!("unknown command\n{}", command_list())),
        },
    }
}

/// Lists every sub-command for the usage message.
fn command_list() -> String {
    let mut names: Vec<&str> = STUBS.iter().map(|(name, _)| *name).collect();
    names.extend([
        "budget",
        "ci",
        "comments",
        "i18n",
        "orig-check",
        "ui-rule",
        "layers",
        "boundaries",
        "contracts",
        "duplicates",
        "deny",
        "gen-config",
    ]);
    names.sort_unstable();
    format!("commands: {}", names.join(", "))
}

/// `cargo xtask ci`: fmt, clippy, every checker, then the workspace tests; stops at the first failure.
fn ci() -> Result<(), String> {
    // 1. Formatting and lints first: they are the cheapest and fail most often.
    cargo(&["fmt", "--all", "--", "--check"])?;
    cargo(&["clippy", "--workspace", "--all-targets", "--", "-D", "warnings"])?;
    // 2. The structural checkers, each through this binary so a stub and a real check run the same way.
    for check in CI_CHECKS {
        run(check, &[])?;
    }
    // 3. Ownership of every `$TS` card, traceability of every done card, and an up-to-date status board.
    run("trace", &["--check-ports".to_owned()])?;
    run("trace", &["--enforce".to_owned()])?;
    run("status", &["--check".to_owned()])?;
    run("fixtures", &["--check".to_owned()])?;
    run("fixtures", &["--check-oracle".to_owned()])?;
    // 4. Unit, feature and fake-contract tests last.
    cargo(&["test", "--workspace"])
}

/// Runs `cargo <args>` in the current directory and maps a non-zero exit to an error.
fn cargo(args: &[&str]) -> Result<(), String> {
    println!("$ cargo {}", args.join(" "));
    let status = Command::new("cargo")
        .args(args)
        .status()
        .map_err(|error| format!("cannot start cargo: {error}"))?;
    // A failing step stops `ci` so its output is the last thing printed.
    if status.success() {
        Ok(())
    } else {
        Err(format!("`cargo {}` failed", args.join(" ")))
    }
}
