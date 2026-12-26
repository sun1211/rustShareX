//! `sharex action run` and `sharex action list`: the desktop's actions on a file.
//!
//! Ported from: `$TS` `apps/cli/test/action.test.ts` (2 cases).

use crate::support::{Cli, EXIT_FAILED, EXIT_NOT_FOUND, EXIT_OK, EXIT_USAGE, Run};
use serde_json::{Value, json};

/// The program that writes its input in upper case to its output path (argv: input, output), and the interpreter that
/// runs it (`$TS` used `node upper.cjs`; here the platform's shell, a program started by argv with no shell string).
#[cfg(unix)]
fn upper_program(cli: &Cli) -> (String, String) {
    let script = cli.path("upper.sh");
    cli.write("upper.sh", "#!/bin/sh\ntr 'a-z' 'A-Z' < \"$1\" > \"$2\"\n");
    (
        "/bin/sh".to_owned(),
        format!("\"{}\" %input %output", script.display()),
    )
}

/// The same program for Windows: a PowerShell script.
#[cfg(windows)]
fn upper_program(cli: &Cli) -> (String, String) {
    let script = cli.path("upper.ps1");
    cli.write(
        "upper.ps1",
        "param($in, $out)\r\nSet-Content -NoNewline -Path $out -Value ((Get-Content -Raw $in).ToUpper())\r\n",
    );
    // An action names its program file (`run_program` looks for it on disk), so the full path, not a name on PATH
    let system = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_owned());
    (
        format!("{system}\\System32\\WindowsPowerShell\\v1.0\\powershell.exe"),
        format!("-NoProfile -File \"{}\" %input %output", script.display()),
    )
}

/// The desktop's `ApplicationConfig` with three actions: one keeps its input, one deletes it (inactive, still runnable),
/// one points at a program that does not exist; the first two take `.md` files only.
fn app_config(program: &str, args: &str, missing: &str) -> Value {
    json!({
        "DefaultTaskSettings": {
            "ExternalPrograms": [
                { "IsActive": true, "Name": "Upper", "Path": program, "Args": args, "OutputExtension": "txt", "Extensions": "md", "HiddenWindow": true, "DeleteInputFile": false },
                { "IsActive": false, "Name": "Upper and delete", "Path": program, "Args": args, "OutputExtension": "out", "Extensions": "md", "HiddenWindow": true, "DeleteInputFile": true },
                { "IsActive": true, "Name": "Missing program", "Path": missing, "Args": "", "OutputExtension": "", "Extensions": "", "HiddenWindow": true, "DeleteInputFile": false }
            ]
        }
    })
}

/// Arranges the program, the desktop settings in the personal folder and the input file (`$TS` `arrange`).
fn arrange(cli: &Cli) {
    // The program, the settings in the personal folder, and the input file
    let (program, args) = upper_program(cli);
    let missing = cli.path("no-such-program").to_string_lossy().into_owned();
    cli.write_personal(&[("ApplicationConfig.json", app_config(&program, &args, &missing))]);
    cli.write("note.md", "hello action");
}

/// Asserts a usage error of `action` (the code the `$TS` test names `EXIT.usage`).
fn assert_usage(run: &Run) {
    run.usage_error("action");
    assert_eq!(run.code, EXIT_USAGE, "{}", run.describe());
}

/// Covers: [F-T-32]
/// Ported: $TS apps/cli/test/action.test.ts:33
/// "[F-T-32] runs the named action through core (argv, no shell) and prints the file it produced"
#[test]
fn runs_the_named_action_through_core_and_prints_the_file_it_produced() {
    let cli = Cli::new();
    // Setup: the upper-case action and a markdown file
    arrange(&cli);
    let result = cli.run(&["action", "run", "Upper", "note.md"]);
    // The output path is the input's folder and name with the output extension
    result
        .exits(EXIT_OK)
        .stdout_is(&format!("{}\n", cli.path("note.txt").display()));
    assert_eq!(cli.read("note.txt"), b"HELLO ACTION");
    // DeleteInputFile: the input goes once the new file exists (an inactive action still runs from the menu)
    let deleting = cli.run(&["action", "run", "Upper and delete", "note.md", "--json"]);
    deleting.ok();
    let json = deleting.json();
    assert_eq!(json["ok"], true, "{}", deleting.describe());
    assert_eq!(json["action"], "Upper and delete", "{}", deleting.describe());
    assert_eq!(
        json["output"],
        cli.path("note.out").to_string_lossy().as_ref(),
        "{}",
        deleting.describe()
    );
    assert_eq!(json["deletedInput"], true, "{}", deleting.describe());
    assert!(
        !cli.exists("note.md"),
        "the input is deleted after the output exists"
    );
}

/// Covers: [F-T-32]
/// Ported: $TS apps/cli/test/action.test.ts:48
/// "[F-T-32] lists the actions; refuses a file the filter rejects, an unknown name, a missing file or program"
#[test]
fn lists_the_actions_and_refuses_a_filtered_file_an_unknown_name_a_missing_file_or_program() {
    let cli = Cli::new();
    // Setup: the actions and a file of another type
    arrange(&cli);
    cli.write("pic.png", "x");
    // `list --json` names every action in settings order, active or not
    let listed = cli.run(&["action", "list", "--json"]);
    listed.ok();
    let names: Vec<String> = listed
        .json()
        .as_array()
        .map(|rows| {
            rows.iter()
                .map(|row| row["name"].as_str().unwrap_or_default().to_owned())
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(
        names,
        ["Upper", "Upper and delete", "Missing program"],
        "{}",
        listed.describe()
    );
    // The extension filter (Original: CheckExtension) refuses a .png for a .md action, with this exact message
    cli.run(&["action", "run", "Upper", "pic.png"])
        .exits(EXIT_FAILED)
        .stderr_is_exactly("The action \"Upper\" does not take this file (extensions: md).\n");
    // An unknown action or input is not found
    cli.run(&["action", "run", "Nope", "note.md"])
        .exits(EXIT_NOT_FOUND);
    cli.run(&["action", "run", "Upper", "gone.md"])
        .exits(EXIT_NOT_FOUND);
    // A program that cannot run fails
    cli.run(&["action", "run", "Missing program", "note.md"])
        .exits(EXIT_FAILED);
    // A missing argument and no sub-command are usage errors of `action`
    assert_usage(&cli.run(&["action", "run", "Upper"]));
    assert_usage(&cli.run(&["action"]));
}
