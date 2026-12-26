//! `cargo xtask <check>`: the repository's task runner (convention §2).
//!
//! Original: none. Ported from: `$TS tools/` (the Node check scripts), card by card (R0-03..R0-06).
// xtask is the one place that may print and, in tests, unwrap (convention §7).
#![forbid(unsafe_code)]
#![allow(clippy::print_stdout, clippy::print_stderr)]

mod budget;
mod clean;
mod comments;
mod e2e;
mod fixtures;
mod gen_config;
mod gen_theme;
mod i18n;
mod i18n_import;
mod orig_check;
mod package;
mod parity;
mod parity_image;
mod parity_report;
mod port_count;
mod resource;
mod resource_rules;
mod settings_readers;
mod status;
mod structure;
mod studio_sync;
mod trace;
mod ui_rule;
mod whisper;

use std::process::{Command, ExitCode};

/// A sub-command that is not implemented yet: its name and the card that makes it real.
const STUBS: &[(&str, &str)] = &[];

/// Checks `ci` runs after fmt and clippy and before the tests, in the order of plan README §8.
const CI_CHECKS: &[&str] = &[
    // Reads a commit of the old app that is not on GitHub; on Linux it is run by hand (owner decision, 2026-12-26)
    #[cfg(not(target_os = "linux"))]
    "orig-check",
    "layers",
    "boundaries",
    "contracts",
    "duplicates",
    "comments",
    "ui-rule",
    "settings-readers",
    "resource-rules",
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
            // "NOT VERIFIED" (a measurement that needs a quiet environment) is neither a pass nor a broken gate: exit code 3
            if message.starts_with("NOT VERIFIED") {
                return ExitCode::from(3);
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
        "ci" => ci(rest),
        "clean" => clean::run(rest),
        "comments" => comments::run(rest),
        "i18n" => i18n::run(rest),
        "i18n-import" => i18n_import::run(rest),
        "orig-check" => orig_check::run(rest),
        "parity" => parity::run(rest),
        "ui-rule" => ui_rule::run(rest),
        "layers" => structure::layers(rest),
        "boundaries" => structure::boundaries(rest),
        "contracts" => structure::contracts(rest),
        "duplicates" => structure::duplicates(rest),
        "deny" => structure::deny(rest),
        "studio-sync" => studio_sync::run(rest),
        "trace" => trace::run(rest),
        "status" => status::run(rest),
        "fixtures" => fixtures::run(rest),
        "e2e" => e2e::run(rest),
        "gen-config" => gen_config::run(rest),
        "gen-theme" => gen_theme::run(rest),
        "port-count" => port_count::run(rest),
        "resource" => resource::run(rest),
        "settings-readers" => settings_readers::run(rest),
        "resource-rules" => resource_rules::run(rest),
        "whisper" => whisper::run(rest),
        "package" => package::run(),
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
        "clean",
        "comments",
        "i18n",
        "i18n-import",
        "orig-check",
        "parity",
        "resource",
        "ui-rule",
        "layers",
        "boundaries",
        "contracts",
        "duplicates",
        "deny",
        "gen-config",
        "gen-theme",
        "e2e",
        "settings-readers",
        "resource-rules",
        "studio-sync",
        "whisper",
        "package",
    ]);
    names.sort_unstable();
    format!("commands: {}", names.join(", "))
}

/// `cargo xtask ci [--no-e2e]`: fmt, clippy, every checker, then the workspace tests; stops at the first failure. `--no-e2e` leaves
/// out the E2E suites, for a CI that runs them in a job of their own.
fn ci(rest: &[String]) -> Result<(), String> {
    // A mistyped option must not run the wrong gate
    if let Some(unknown) = rest.iter().find(|arg| *arg != "--no-e2e") {
        return Err(format!(
            "unknown option {unknown}; usage: cargo xtask ci [--no-e2e]"
        ));
    }
    // 1. Formatting and lints first: they are the cheapest and fail most often.
    format_check()?;
    cargo(&["clippy", "--workspace", "--all-targets", "--", "-D", "warnings"])?;
    // 2. The structural checkers, each through this binary so a stub and a real check run the same way.
    for check in CI_CHECKS {
        run(check, &[])?;
    }
    // 3. Ownership of every `$TS` card, traceability of every done card, and an up-to-date status board.
    // The ownership check reads the same commit as `orig-check`
    #[cfg(not(target_os = "linux"))]
    run("trace", &["--check-ports".to_owned()])?;
    run("trace", &["--enforce".to_owned()])?;
    run("status", &["--check".to_owned()])?;
    run("fixtures", &["--check".to_owned()])?;
    run("fixtures", &["--check-oracle".to_owned()])?;
    // 4. The e2e build of the app (control channel, SHAREX_E2E_* fakes) is lint-clean and tested too.
    cargo(&[
        "clippy",
        "-p",
        "sharex-desktop",
        "--all-targets",
        "--features",
        "e2e",
        "--",
        "-D",
        "warnings",
    ])?;
    // The suites of `tests/e2e/` run through `cargo xtask e2e`, which also stops the apps a suite leaves running.
    cargo(&[
        "test",
        "-p",
        "sharex-desktop",
        "--features",
        "e2e",
        "--lib",
        "--test",
        "control",
        "--test",
        "startup",
    ])?;
    // The suites take about two hours, so they can be left to another job
    if rest.is_empty() {
        run("e2e", &[])?;
    }
    // 5. Invariant I14: a normal build of the app never links the control channel.
    release_has_no_e2e()?;
    // 6. Unit, feature and fake-contract tests last.
    cargo(&["test", "--workspace"])
}

/// The format check of every package of this checkout.
fn format_check() -> Result<(), String> {
    // Windows limits a command line to 32 767 characters and `--all` hands rustfmt every target file at once (os error 206),
    // so there each package is checked on its own. The other systems keep the single call.
    if !cfg!(windows) {
        return cargo(&["fmt", "--all", "--", "--check"]);
    }
    let root = std::env::current_dir().map_err(|error| format!("cannot read the current folder: {error}"))?;
    // The same packages `--all` covers: the workspace members and their path dependencies
    // By manifest, not by `-p`: the vendored frame loop is not a workspace member
    for manifest in structure::local_manifests(&root)? {
        cargo(&["fmt", "--manifest-path", &manifest, "--", "--check"])?;
    }
    Ok(())
}

/// Invariant I14: `cargo tree` of the app without features must not contain the control crate.
fn release_has_no_e2e() -> Result<(), String> {
    let output = Command::new("cargo")
        .args(["tree", "-p", "sharex-desktop", "-e", "normal", "--prefix", "none"])
        .output()
        .map_err(|error| format!("cannot start cargo tree: {error}"))?;
    let tree = String::from_utf8_lossy(&output.stdout);
    // Any line naming the control crate means the e2e feature leaked into the default build
    if tree.lines().any(|line| line.starts_with("sx-control ")) {
        return Err("I14: `sharex-desktop` links `sx-control` without the `e2e` feature".to_owned());
    }
    println!("xtask i14: ok (no sx-control without --features e2e)");
    Ok(())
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
