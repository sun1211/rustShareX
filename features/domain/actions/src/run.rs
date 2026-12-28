//! Running programs on a file, as plain functions over the platform traits so they can be tested without a kernel.
//!
//! Original: `ExternalProgram.Run`, `WorkerTask.PerformActions`. Ported from: `$TS packages/core/src/services/
//! actions-service.ts`. Argv only, never a shell (convention §11).

use crate::model::ExternalProgram;
use crate::rules::clean_input;
use serde::{Deserialize, Serialize};
use std::path::Path;
use sx_platform::fs::FileSystem;
use sx_platform::process::{ProcessRunner, SpawnRequest};
use sx_tokens::{ActionArgsInput, action_output_path, build_action_argv, matches_action_extension};

/// What a run needs: files, processes and the folder-variable expansion of the program path.
pub struct RunEnv<'a> {
    /// Existence checks and deletes.
    pub fs: &'a dyn FileSystem,
    /// Starts the program.
    pub process: &'a dyn ProcessRunner,
    /// `%MyDocuments%`-style expansion of the program path.
    pub expand: &'a dyn Fn(&str) -> String,
}

/// Why a program did not run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkipReason {
    /// The program has no path.
    NoProgram,
    /// The input is blank, carries a control character or looks like an option.
    BadInput,
    /// The program file does not exist.
    ProgramMissing,
    /// The input's extension is not in the program's filter.
    Filtered,
}

/// The file a run leaves for the pipeline.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionRun {
    /// The file the pipeline continues with (the input when the program produced nothing new).
    pub path: String,
    /// The input to delete after the switch (`DeleteInputFile` and the paths differ).
    pub delete_input: Option<String>,
}

/// How one run ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunOutcome {
    /// Not started.
    Skipped(SkipReason),
    /// The program could not be started (or waited for).
    StartFailed,
    /// The program ran to its end; the exit code is not judged (the original only looks for the output file).
    Ran(ActionRun),
}

impl RunOutcome {
    /// The text kept in the state.
    pub fn key(&self) -> &'static str {
        match self {
            RunOutcome::Skipped(SkipReason::NoProgram) => "skipped_no_program",
            RunOutcome::Skipped(SkipReason::BadInput) => "skipped_bad_input",
            RunOutcome::Skipped(SkipReason::ProgramMissing) => "skipped_missing",
            RunOutcome::Skipped(SkipReason::Filtered) => "skipped_filtered",
            RunOutcome::StartFailed => "start_failed",
            RunOutcome::Ran(_) => "ran",
        }
    }
}

/// Whether a path exists.
fn exists(fs: &dyn FileSystem, path: &str) -> bool {
    fs.stat(Path::new(path)).is_ok()
}

/// Runs one program on `raw_input`.
pub fn run_program(env: &RunEnv<'_>, program: &ExternalProgram, raw_input: &str) -> RunOutcome {
    let path = (env.expand)(program.path.as_deref().unwrap_or(""));
    // 1. The program must have a path (a NUL cannot be part of one).
    if path.trim().is_empty() || path.contains('\0') {
        return RunOutcome::Skipped(SkipReason::NoProgram);
    }
    // 2. The input must be a real path, not an option.
    let Some(input) = clean_input(raw_input) else {
        return RunOutcome::Skipped(SkipReason::BadInput);
    };
    // 3. The program file must exist.
    if !exists(env.fs, &path) {
        return RunOutcome::Skipped(SkipReason::ProgramMissing);
    }
    // 4. The extension filter.
    if !matches_action_extension(&input, program.extensions.as_deref()) {
        return RunOutcome::Skipped(SkipReason::Filtered);
    }
    // 5. Output path (input folder + name + OutputExtension) and the argv from the template; an empty template means
    // just the input file. `%output` only has a value when an output extension is set.
    let has_output = program
        .output_extension
        .as_deref()
        .is_some_and(|e| !e.trim().is_empty());
    let output = action_output_path(&input, program.output_extension.as_deref());
    let args = build_action_argv(
        &program.args,
        &ActionArgsInput {
            input: &input,
            output: has_output.then_some(output.as_str()),
        },
    );
    // 6. Start it and wait for the exit.
    let started = env.process.spawn(SpawnRequest {
        program: path,
        args,
        ..SpawnRequest::default()
    });
    // A program that cannot start ends the run as a failure.
    let mut child = match started {
        Ok(child) => child,
        // The runner refused (missing file, no permission).
        Err(_) => return RunOutcome::StartFailed,
    };
    // A wait that fails is the same failure.
    if child.wait().is_err() {
        // Nothing to look at.
        return RunOutcome::StartFailed;
    }
    // 7. An output file replaces the input; the input is deleted afterwards when asked and different.
    if has_output && exists(env.fs, &output) {
        // The same file in another case (an in-place conversion) must not be deleted.
        let differs = input.to_lowercase() != output.to_lowercase();
        // The pipeline continues with the output.
        return RunOutcome::Ran(ActionRun {
            delete_input: (program.delete_input_file && differs).then_some(input),
            path: output,
        });
    }
    RunOutcome::Ran(ActionRun {
        path: input,
        delete_input: None,
    })
}

/// What a list run left.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunAll {
    /// The final file.
    pub file_path: String,
    /// Whether it differs from the start file.
    pub changed: bool,
    /// Programs that ran.
    pub ran: usize,
    /// Programs that are missing or could not be started.
    pub failed: usize,
    /// Inputs that could not be deleted (the new file is kept either way).
    pub delete_failures: usize,
}

/// What the user is told about a run that did nothing, by the key of its outcome; `None` for one that ran.
pub fn refusal_text(outcome: &str) -> Option<&'static str> {
    // One text per reason
    match outcome {
        "skipped_no_program" | "skipped_missing" => Some(PROGRAM_MISSING),
        "skipped_filtered" => Some("This action is not set up for files of this type."),
        "start_failed" => Some("The program of this action could not be started."),
        _ => None,
    }
}

/// What the user is told when a program is not there.
const PROGRAM_MISSING: &str = "The program of this action was not found. Check it in Task settings.";

/// Runs every active program in order; each sees the previous result.
pub fn run_all(env: &RunEnv<'_>, programs: &[ExternalProgram], file_path: &str) -> RunAll {
    // The start file as the programs will see it (quotes dropped); a bad one runs nothing.
    let start = clean_input(file_path).unwrap_or_else(|| file_path.to_owned());
    let mut current = start.clone();
    let (mut ran, mut failed, mut delete_failures) = (0, 0, 0);
    // Active programs run in the order of the list.
    for program in programs.iter().filter(|p| p.is_active) {
        // Skipped or failed: the pipeline continues with the file it has.
        let outcome = run_program(env, program, &current);
        // A program left out for the file's type is as the user set it up; one that cannot run is counted
        let broken = matches!(
            outcome,
            RunOutcome::StartFailed | RunOutcome::Skipped(SkipReason::NoProgram | SkipReason::ProgramMissing)
        );
        failed += usize::from(broken);
        // Only a program that ran changes the file
        let RunOutcome::Ran(result) = outcome else {
            continue;
        };
        ran += 1;
        current = result.path;
        // Delete the old input only after the switch, and never lose the new file if deleting fails.
        if let Some(old) = result.delete_input
            && env.fs.delete(Path::new(&old)).is_err()
        {
            delete_failures += 1;
        }
    }
    RunAll {
        changed: current != start,
        file_path: current,
        ran,
        failed,
        delete_failures,
    }
}
