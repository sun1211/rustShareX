//! From parsed commands to intents (Original: `ShareXCLIManager.UseCommandLineArgs` + startup flag readers).

use sx_contracts::jobs::JobKind;

use crate::parse::{CliCommand, has_command, is_command_named};

/// Startup-only flags (flow 18 §1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StartupOptions {
    /// `-silent` / `-s`: start hidden (only effective with a tray icon).
    pub silent: bool,
    /// `-multi` / `-m`: skip single-instance forwarding.
    pub multi: bool,
    /// `-portable` / `-p`.
    pub portable: bool,
    /// `-sandbox`.
    pub sandbox: bool,
    /// `-NoHotkeys`: suppress only the failed-hotkeys message.
    pub no_hotkeys: bool,
    /// `-AutoClose`: exit when the task queue becomes idle.
    pub auto_close: bool,
}

/// Reads the startup flags.
pub fn read_startup_options(commands: &[CliCommand]) -> StartupOptions {
    // Each option is on when any of its flag names is present
    StartupOptions {
        silent: has_command(commands, &["silent", "s"]),
        multi: has_command(commands, &["multi", "m"]),
        portable: has_command(commands, &["portable", "p"]),
        sandbox: has_command(commands, &["sandbox"]),
        no_hotkeys: has_command(commands, &["NoHotkeys"]),
        auto_close: has_command(commands, &["AutoClose"]),
    }
}

/// What a command line asks the app to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppIntent {
    /// `-CustomUploader <file.sxcu>`.
    ImportCustomUploader {
        /// The `.sxcu` path as given.
        file: String,
    },
    /// `-ImageEffect <file.sxie>`.
    ImportImageEffect {
        /// The `.sxie` path as given.
        file: String,
    },
    /// `-<JobName> [file]` runs with the default task settings; the file (if given) exists.
    Job {
        /// The job.
        job: JobKind,
        /// The absolute path of the named file.
        file_path: Option<String>,
    },
    /// `-workflow "<description>"`.
    Workflow {
        /// The workflow description to look up.
        description: String,
    },
    /// `-NativeMessagingInput <file.json>`: the browser extension handing over a request.
    NativeMessagingInput {
        /// The temp file holding the message.
        file: String,
    },
    /// A bare URL: download and upload.
    UploadUrl {
        /// The URL.
        url: String,
        /// The `-task` workflow description, if any.
        workflow: Option<String>,
    },
    /// A bare path: upload the file or folder.
    UploadFile {
        /// The path as given.
        path: String,
        /// The `-task` workflow description, if any.
        workflow: Option<String>,
    },
}

/// The environment the intent builder asks about.
pub trait IntentEnv {
    /// True when the file exists.
    fn file_exists(&self, path: &str) -> bool;
    /// Resolves a possibly relative path against the working directory.
    fn absolute_path(&self, path: &str) -> String;
    /// True when the text is a valid URL.
    fn is_valid_url(&self, text: &str) -> bool;
}

/// Why a command was understood but skipped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkipReason {
    /// The named file does not exist.
    MissingFile,
    /// The parameter has the wrong extension.
    BadExtension,
    /// Not a known command.
    Unknown,
    /// The command needs a parameter and has none.
    NoParameter,
}

/// A skipped command and why (logged by the caller).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkippedCommand {
    /// The command name without the hyphen.
    pub command: String,
    /// Why it was skipped.
    pub reason: SkipReason,
}

/// The intents of a command line, plus what was skipped.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IntentResult {
    /// Intents in command-line order.
    pub intents: Vec<AppIntent>,
    /// Commands that were understood but skipped.
    pub skipped: Vec<SkippedCommand>,
}

/// Flags consumed elsewhere (startup options and `-task`): never reported as unknown.
const KNOWN_FLAGS: [&str; 10] = [
    "silent",
    "s",
    "multi",
    "m",
    "portable",
    "p",
    "sandbox",
    "nohotkeys",
    "autoclose",
    "task",
];

/// True when the parameter exists and ends with the extension (case-insensitive).
fn ends_with(parameter: Option<&str>, ext: &str) -> bool {
    parameter.is_some_and(|p| p.to_lowercase().ends_with(ext))
}

/// The catalog job with this name, ignoring case.
fn job_by_name(name: &str) -> Option<JobKind> {
    let wanted = name.to_lowercase();
    JobKind::ALL
        .into_iter()
        .find(|job| job.row().name.to_lowercase() == wanted)
}

/// Why an import command was skipped: no parameter at all, or the wrong extension.
fn import_skip(command: &CliCommand) -> SkippedCommand {
    SkippedCommand {
        command: command.command.clone(),
        // Missing parameter and wrong extension are reported differently
        reason: if command.parameter.is_none() {
            SkipReason::NoParameter
        } else {
            SkipReason::BadExtension
        },
    }
}

/// Builds the intents; `-task` names the workflow for bare uploads only (the executor matches it exactly).
pub fn build_intents(commands: &[CliCommand], env: &dyn IntentEnv) -> IntentResult {
    // 1. `-task` names the workflow for bare uploads; it is read first because it may come after them
    let task: Option<String> = commands
        .iter()
        .find(|c| {
            c.is_command
                && is_command_named(c, "task")
                && c.parameter.as_deref().is_some_and(|p| !p.is_empty())
        })
        .and_then(|c| c.parameter.clone());
    let mut result = IntentResult::default();
    // 2. Walk the commands in order; each becomes an intent or a recorded skip
    for c in commands {
        let parameter = c.parameter.as_deref();
        // A bare value (no hyphen) is something to upload: a URL or a file/folder path
        if !c.is_command {
            // A valid URL downloads and uploads, anything else uploads as a file or folder
            result.intents.push(if env.is_valid_url(&c.command) {
                AppIntent::UploadUrl {
                    url: c.command.clone(),
                    workflow: task.clone(),
                }
            } else {
                AppIntent::UploadFile {
                    path: c.command.clone(),
                    workflow: task.clone(),
                }
            });
            continue;
        }
        // `-CustomUploader <file.sxcu>` imports a custom uploader
        if is_command_named(c, "CustomUploader") {
            // Import commands need a parameter with the right extension
            match parameter.filter(|_| ends_with(parameter, ".sxcu")) {
                Some(file) => result.intents.push(AppIntent::ImportCustomUploader {
                    file: file.to_owned(),
                }),
                None => result.skipped.push(import_skip(c)),
            }
            continue;
        }
        // `-ImageEffect <file.sxie>` imports an image effect preset
        if is_command_named(c, "ImageEffect") {
            // Only `.sxie` files are accepted
            match parameter.filter(|_| ends_with(parameter, ".sxie")) {
                Some(file) => result.intents.push(AppIntent::ImportImageEffect {
                    file: file.to_owned(),
                }),
                None => result.skipped.push(import_skip(c)),
            }
            continue;
        }
        // `-NativeMessagingInput <file.json>` is the browser extension handing over a request
        if is_command_named(c, "NativeMessagingInput") {
            // Only `.json` files are accepted
            match parameter.filter(|_| ends_with(parameter, ".json")) {
                Some(file) => result.intents.push(AppIntent::NativeMessagingInput {
                    file: file.to_owned(),
                }),
                None => result.skipped.push(import_skip(c)),
            }
            continue;
        }
        // `-workflow "<description>"` runs a saved workflow; the executor looks it up
        if is_command_named(c, "workflow") {
            // A workflow needs a non-empty description
            match parameter.filter(|p| !p.is_empty()) {
                Some(description) => {
                    result.intents.push(AppIntent::Workflow {
                        description: description.to_owned(),
                    });
                }
                None => result.skipped.push(SkippedCommand {
                    command: c.command.clone(),
                    reason: SkipReason::NoParameter,
                }),
            }
            continue;
        }
        // `-<JobName> [file]`: any catalog job by name (case-insensitive), always with the default task settings
        if let Some(job) = job_by_name(&c.command) {
            // No file given → run the job as is (capture jobs need none)
            let Some(file) = parameter.filter(|p| !p.is_empty()) else {
                result.intents.push(AppIntent::Job { job, file_path: None });
                continue;
            };
            let path = env.absolute_path(file);
            // A named file that does not exist skips the whole command (the original throws and logs)
            if env.file_exists(&path) {
                result.intents.push(AppIntent::Job {
                    job,
                    file_path: Some(path),
                });
            } else {
                result.skipped.push(SkippedCommand {
                    command: c.command.clone(),
                    reason: SkipReason::MissingFile,
                });
            }
            continue;
        }
        // Startup flags and `-task` are consumed elsewhere; anything else is ignored like the original
        if !KNOWN_FLAGS.contains(&c.command.to_lowercase().as_str()) {
            result.skipped.push(SkippedCommand {
                command: c.command.clone(),
                reason: SkipReason::Unknown,
            });
        }
    }
    result
}

/// What a second instance sends to the running one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SecondInstance {
    /// No arguments: only show the tray icon again and activate the window.
    pub activate_only: bool,
}

/// Describes the forwarding of a second launch (flow 01 §4): no arguments means "the user launched the app again".
pub fn describe_second_instance(commands: &[CliCommand]) -> SecondInstance {
    SecondInstance {
        activate_only: commands.is_empty(),
    }
}
