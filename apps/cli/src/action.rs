//! `sharex action run <name> <file>` and `sharex action list`: the desktop's actions (external programs) on a file.
//!
//! Original: `TaskHelpers.RunAction` and `ExternalProgram.Run`. Ported from: `$TS` `apps/cli/src/commands/action.ts`.
//! The actions are read from the desktop's settings (never written); the program runs through `sx-feature-actions`
//! (`run_program`: argv built by `sx-tokens`, started by the platform's `ProcessRunner`, never a shell).

use crate::image::args::{self, Flags, Opt, Stop};
use serde_json::json;
use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use sx_config::task::effective::resolve_effective_task_settings;
use sx_config::workflows::hotkey::workflows_of;
use sx_config::workflows::list::find_workflow_by_description;
use sx_feature_actions::ExternalProgram;
use sx_feature_actions::run::{RunEnv, RunOutcome, run_program};
use sx_feature_settings::SettingsDeps;
use sx_feature_settings::store::{self, Kind};
use sx_platform::native::shell::files::NativeFileSystem;
use sx_platform::native::shell::paths::NativePaths;
use sx_platform::native::shell::process::NativeProcessRunner;
use sx_platform::native::unsupported::Unsupported;
use sx_platform::time::SystemClock;
use sx_sharex_json::Value;
use sx_tokens::matches_action_extension;

/// The usage text of `action` (and of every usage error of it).
const USAGE: &str = "Usage: sharex action run <name> <file> [--workflow <name>] [--json]
       sharex action list [--workflow <name>] [--json]

The actions are the desktop's (Task settings > Actions), from the default task settings or from --workflow. <name> is the action's
name; the file must pass its extension filter. Prints the file the action produced (or the input when it produced none).";

/// The options of `action` (`--json` is implicit).
const OPTIONS: &[Opt] = &[Opt::text("workflow", Some('w'))];

/// Runs `sharex action ...` and returns the exit code.
pub(crate) fn run(args: &[String], env: crate::Env, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    args::drive(args, USAGE, out, err, |out, _err| action(args, env, out))
}

/// The settings the actions are read from: the desktop's files of the personal folder, nothing else.
fn settings_deps(env: crate::Env) -> SettingsDeps {
    let paths = NativePaths::detect();
    let os = crate::current_os();
    SettingsDeps {
        fs: Arc::new(NativeFileSystem),
        // The actions hold no secrets, so none are looked up (the answer is `Unsupported`, which reads as "none")
        secrets: Arc::new(Unsupported),
        policy: Arc::new(Unsupported),
        clock: Arc::new(SystemClock),
        personal: Some(crate::personal_folder(env, &paths).to_string_lossy().into_owned()),
        // The config crate names its own platform enum
        os: match os {
            sx_contracts::os::Os::Windows => sx_config::platform::Platform::Windows,
            sx_contracts::os::Os::Macos => sx_config::platform::Platform::Macos,
            sx_contracts::os::Os::Linux => sx_config::platform::Platform::Linux,
        },
        application_version: crate::VERSION.to_owned(),
        // Only the machine-specific uploaders file uses the host name, and it is not read here
        machine_name: String::new(),
        is_64_bit: cfg!(target_pointer_width = "64"),
        cipher: None,
        legacy_decryptor: None,
        install_candidates: Vec::new(),
        personal_config: None,
    }
}

/// The member of an object value.
fn member<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value.as_object().and_then(|object| object.get(key))
}

/// The actions of the default task settings, or of the named workflow (its own, or the defaults where it uses them).
///
/// Ported from: `$TS` `taskSettingsOf` and `GetSafeTaskSettings`.
fn programs_of(env: crate::Env, workflow: Option<&str>) -> Result<Vec<ExternalProgram>, Stop> {
    let deps = settings_deps(env);
    // 1. The application settings, tolerant of a missing or damaged file like the desktop's own start
    let application = store::load(&deps, Kind::Application, &Value::Null)
        .map_err(|e| Stop::failed(format!("The settings could not be read: {e}")))?
        .value;
    let defaults = member(&application, "DefaultTaskSettings")
        .cloned()
        .unwrap_or(Value::Null);
    // 2. A workflow runs with its own task settings, the sections it does not own come from the defaults
    let task = match workflow {
        None => defaults,
        Some(name) => {
            let hotkeys = store::load(&deps, Kind::Hotkeys, &application)
                .map_err(|e| Stop::failed(format!("The settings could not be read: {e}")))?
                .value;
            // The description must match a workflow exactly, as the hotkey list shows it
            let found = find_workflow_by_description(workflows_of(&hotkeys), name)
                .and_then(|found| member(found, "TaskSettings"))
                .filter(|task| !task.is_null())
                .ok_or_else(|| Stop::usage(format!("No workflow is named \"{name}\".")))?;
            resolve_effective_task_settings(found, &defaults)
        }
    };
    // 3. The list of programs; members stored as null read as absent
    let listed = member(&task, "ExternalPrograms").map(Value::to_plain);
    // No list means no actions
    let Some(listed) = listed.filter(|list| !list.is_null()) else {
        return Ok(Vec::new());
    };
    serde_json::to_value(&listed)
        .and_then(serde_json::from_value::<Vec<ExternalProgram>>)
        .map_err(|_| Stop::failed("The actions of the settings could not be read."))
}

/// The command: `run` or `list`.
fn action(args: &[String], env: crate::Env, out: &mut dyn Write) -> Result<i32, Stop> {
    let flags = Flags::parse(args, OPTIONS)?;
    // `run` and `list` are the sub-commands
    let verb = match flags.positionals.first().map(String::as_str) {
        Some(verb @ ("run" | "list")) => verb,
        Some(other) => return Err(Stop::usage(format!("Unknown sub-command: {other}."))),
        None => return Err(Stop::usage("Give a sub-command: run or list.")),
    };
    let (name, file) = (flags.positionals.get(1), flags.positionals.get(2));
    // `run` needs the action and the file
    if verb == "run" && (name.is_none() || file.is_none()) {
        // Nothing is read before the command line is right
        return Err(Stop::usage("Give the action name and the file."));
    }
    // 1. The actions of the desktop's settings (read only)
    let programs = programs_of(env, flags.text("workflow"))?;
    // `list`: the names, active state and filters
    if verb == "list" {
        return list(&flags, &programs, out);
    }
    run_action(
        &flags,
        &programs,
        name.map_or("", String::as_str),
        file.map_or("", String::as_str),
        out,
    )
}

/// `list`: one action per line, or one JSON array.
fn list(flags: &Flags, programs: &[ExternalProgram], out: &mut dyn Write) -> Result<i32, Stop> {
    // JSON: one array; text: one action per line
    if flags.json {
        let rows: Vec<serde_json::Value> = programs
            .iter()
            .map(|p| {
                json!({
                    "name": p.name,
                    "path": p.path.clone().unwrap_or_default(),
                    "isActive": p.is_active,
                    "extensions": p.extensions.clone().unwrap_or_default(),
                })
            })
            .collect();
        args::print_json(out, &serde_json::Value::Array(rows));
    } else {
        // Name, program and, when there is a filter, the extensions in brackets
        for p in programs {
            let extensions = p.extensions.as_deref().unwrap_or_default();
            // No filter prints nothing after the path
            let filter = if extensions.is_empty() {
                String::new()
            } else {
                format!("\t({extensions})")
            };
            // A closed pipe is not a failure of the command
            let _ = writeln!(
                out,
                "{}\t{}{filter}",
                p.name,
                p.path.as_deref().unwrap_or_default()
            );
        }
    }
    Ok(crate::EXIT_OK)
}

/// `run`: the named action on the file; prints the file it produced.
fn run_action(
    flags: &Flags,
    programs: &[ExternalProgram],
    name: &str,
    file: &str,
    out: &mut dyn Write,
) -> Result<i32, Stop> {
    let fs = NativeFileSystem;
    // 2. The action, by its exact name like the menu (an inactive one runs too: the menu lists every action)
    let program = programs
        .iter()
        .find(|p| p.name == name)
        .ok_or_else(|| Stop::not_found(format!("No action is named \"{name}\".")))?;
    let input = args::resolve(file);
    // 3. The input must exist and pass the action's extension filter (Original: ExternalProgram.CheckExtension)
    if !args::exists(&fs, &input) {
        return Err(Stop::not_found(format!("File not found: {file}")));
    }
    let input_text = input.to_string_lossy().into_owned();
    // A file the filter refuses is reported instead of silently skipped
    if !matches_action_extension(&input_text, program.extensions.as_deref()) {
        return Err(Stop::failed(format!(
            "The action \"{name}\" does not take this file (extensions: {}).",
            program.extensions.as_deref().unwrap_or_default()
        )));
    }
    // 4. Run it and wait; the output file, if any, is what the pipeline would continue with
    let runner = NativeProcessRunner;
    let env = RunEnv {
        fs: &fs,
        process: &runner,
        // The program path is used as written (no folder variables on the command line)
        expand: &|path: &str| path.to_owned(),
    };
    // The program ran, or it could not (it is missing, refused the input or could not start)
    let ran = match run_program(&env, program, &input_text) {
        RunOutcome::Ran(ran) => ran,
        RunOutcome::Skipped(_) | RunOutcome::StartFailed => {
            // The message names the program so a wrong path is easy to see
            return Err(Stop::failed(format!(
                "The action \"{name}\" could not run (is {} installed?).",
                program.path.as_deref().unwrap_or_default()
            )));
        }
    };
    // 5. DeleteInputFile: the input goes only once the new file exists (the run said so), never on failure
    if let Some(old) = &ran.delete_input {
        sx_platform::fs::FileSystem::delete(&fs, Path::new(old))
            .map_err(|e| Stop::failed(format!("{old}: {e}")))?;
    }
    // JSON: the files; text: the file to continue with
    if flags.json {
        args::print_json(
            out,
            &json!({
                "ok": true,
                "action": program.name,
                "input": input_text,
                "output": ran.path,
                "deletedInput": ran.delete_input.is_some(),
            }),
        );
    } else {
        // A closed pipe is not a failure of the command
        let _ = writeln!(out, "{}", ran.path);
    }
    Ok(crate::EXIT_OK)
}
