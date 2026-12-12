//! The command framework shared by the verbs: flag parsing, the usage and failure errors, and the exit-code mapping.
//!
//! Ported from: `$TS` `apps/cli/src/cli.ts` (`parseFlags`, `UsageError`, `CommandFailure`, `readInput`, `printJson`,
//! `printLine`) and the catch clauses of `runCli`.

use crate::{EXIT_FAILED, EXIT_USAGE};
use std::io::{IsTerminal, Read, Write};
use std::path::{Component, Path, PathBuf};
use sx_platform::fs::FileSystem;

/// Exit code: a named input (file, folder, database) does not exist (`$TS` `EXIT.notFound`).
pub(crate) const EXIT_NOT_FOUND: i32 = 3;

/// Why a verb did not finish normally.
pub(crate) enum CliError {
    /// A mistake in the command line itself: printed with the command's usage, exit code 2.
    Usage(String),
    /// A failure the user should read as is, with its exit code (1 failed, 3 missing input).
    Failed {
        /// What went wrong.
        message: String,
        /// The exit code.
        code: i32,
    },
}

impl CliError {
    /// A usage error with its message.
    pub(crate) fn usage(message: impl Into<String>) -> Self {
        Self::Usage(message.into())
    }

    /// A failure with exit code 1.
    pub(crate) fn failed(message: impl Into<String>) -> Self {
        Self::Failed {
            message: message.into(),
            code: EXIT_FAILED,
        }
    }

    /// A missing input with exit code 3.
    pub(crate) fn not_found(message: impl Into<String>) -> Self {
        Self::Failed {
            message: message.into(),
            code: EXIT_NOT_FOUND,
        }
    }
}

/// What a verb returns: the exit code of a normal end, or the error that ends it.
pub(crate) type CliResult = Result<i32, CliError>;

/// Prints a verb's error as `runCli` does and returns the exit code of the whole run.
pub(crate) fn report(result: CliResult, usage: &str, err: &mut dyn Write) -> i32 {
    // A normal end carries its own code; each error prints its message the way the original does
    match result {
        Ok(code) => code,
        // A mistake in the command line: the message, a blank line and the usage
        Err(CliError::Usage(message)) => {
            let _ = write!(err, "{message}\n\n{usage}\n");
            EXIT_USAGE
        }
        // A failure with its own exit code
        Err(CliError::Failed { message, code }) => {
            let _ = writeln!(err, "{message}");
            code
        }
    }
}

/// One flag of a verb (`$TS` `FlagSpec` entry).
pub(crate) struct Flag {
    /// The long name without the dashes.
    name: &'static str,
    /// The one-letter form, if any.
    short: Option<char>,
    /// True when the flag takes a value, false for a switch.
    takes_value: bool,
}

impl Flag {
    /// A flag with a value (`--name value`, `--name=value`, `-s value`).
    pub(crate) const fn value(name: &'static str, short: Option<char>) -> Self {
        Self {
            name,
            short,
            takes_value: true,
        }
    }

    /// A switch (`--name`).
    pub(crate) const fn switch(name: &'static str) -> Self {
        Self {
            name,
            short: None,
            takes_value: false,
        }
    }
}

/// The flags and positional arguments of one command line (`$TS` `ParsedFlags`).
pub(crate) struct Args {
    /// Each flag given, in order, with its value (`None` for a switch).
    flags: Vec<(&'static str, Option<String>)>,
    /// The arguments that are not flags, in order.
    pub(crate) positionals: Vec<String>,
}

impl Args {
    /// The value of the last `--name value` given, if any.
    pub(crate) fn value(&self, name: &str) -> Option<&str> {
        self.flags
            .iter()
            .rev()
            .find(|(flag, _)| *flag == name)
            .and_then(|(_, value)| value.as_deref())
    }

    /// Every value of a repeatable flag (`--answer` given twice), in the order given.
    pub(crate) fn all(&self, name: &str) -> Vec<&str> {
        self.flags
            .iter()
            .filter(|(flag, _)| *flag == name)
            .filter_map(|(_, value)| value.as_deref())
            .collect()
    }

    /// True when the flag or switch was given.
    pub(crate) fn has(&self, name: &str) -> bool {
        self.flags.iter().any(|(flag, _)| *flag == name)
    }

    /// A numeric flag (`$TS` `numberFlag`): the fallback when absent, a usage error when the text is no number.
    pub(crate) fn number(&self, name: &str, fallback: f64) -> Result<f64, CliError> {
        // Not given keeps the default
        let Some(raw) = self.value(name) else {
            return Ok(fallback);
        };
        // JavaScript's `Number("")` is 0; any other text must parse and be finite
        let value = if raw.trim().is_empty() {
            Some(0.0)
        } else {
            raw.trim().parse::<f64>().ok()
        };
        // Infinity and NaN are no numbers either
        match value {
            Some(number) if number.is_finite() => Ok(number),
            Some(_) | None => Err(CliError::usage(format!("--{name} needs a number."))),
        }
    }

    /// True when `--json` was given.
    pub(crate) fn json(&self) -> bool {
        self.has("json")
    }
}

/// Parses `args` against `spec` plus the `--json` switch every command accepts; an unknown flag or a flag without its
/// value is a usage error (`$TS` `parseFlags` over `node:util` `parseArgs` in strict mode).
pub(crate) fn parse(args: &[String], spec: &[Flag]) -> Result<Args, CliError> {
    let json = Flag::switch("json");
    let known = |long: Option<&str>, short: Option<char>| {
        spec.iter()
            .chain(std::iter::once(&json))
            .find(|f| long.is_some_and(|l| l == f.name) || short.is_some_and(|s| Some(s) == f.short))
    };
    let mut flags: Vec<(&'static str, Option<String>)> = Vec::new();
    let mut positionals: Vec<String> = Vec::new();
    let mut rest = args.iter();
    // Walk the arguments once; a value flag takes the next one
    while let Some(arg) = rest.next() {
        // After `--` everything is a positional
        if arg == "--" {
            positionals.extend(rest.by_ref().cloned());
            break;
        }
        // Split a flag into its name and an inline value (`--name=value`); anything else is a positional
        let (long, short, inline) = if let Some(body) = arg.strip_prefix("--") {
            // `--name=value` carries its value; `--name` alone leaves it to the next argument
            let (name, inline) = match body.split_once('=') {
                Some((name, value)) => (name, Some(value.to_owned())),
                None => (body, None),
            };
            (Some(name.to_owned()), None, inline)
        } else if arg.len() > 1 && arg.starts_with('-') {
            // `-a` or `-avalue`: the letter, and whatever follows it is the value
            let mut letters = arg.chars().skip(1);
            let letter = letters.next();
            let attached: String = letters.collect();
            (None, letter, (!attached.is_empty()).then_some(attached))
        } else {
            positionals.push(arg.clone());
            continue;
        };
        // A flag the command does not have
        let Some(flag) = known(long.as_deref(), short) else {
            return Err(CliError::usage(format!("Unknown option '{arg}'")));
        };
        // A switch takes no value
        if !flag.takes_value {
            // A value glued to a switch is a mistake
            if inline.is_some() {
                return Err(CliError::usage(format!(
                    "Option '--{}' does not take an argument",
                    flag.name
                )));
            }
            flags.push((flag.name, None));
            continue;
        }
        // The value is the inline one, else the next argument unless that looks like another flag
        let value = match inline {
            Some(value) => value,
            // The next argument is the value unless it looks like another flag (`-` alone is a value: standard input)
            None => match rest.next() {
                Some(next) if next == "-" || !next.starts_with('-') => next.clone(),
                _ => {
                    // No value follows the flag
                    return Err(CliError::usage(format!(
                        "Option '--{} <value>' argument missing",
                        flag.name
                    )));
                }
            },
        };
        flags.push((flag.name, Some(value)));
    }
    Ok(Args { flags, positionals })
}

/// Prints a value as JSON: one document, two-space indent, trailing newline (`$TS` `printJson`).
pub(crate) fn print_json(out: &mut dyn Write, value: &serde_json::Value) {
    let _ = writeln!(out, "{}", serde_json::to_string_pretty(value).unwrap_or_default());
}

/// Prints one line (`$TS` `printLine`).
pub(crate) fn print_line(out: &mut dyn Write, text: &str) {
    let _ = writeln!(out, "{text}");
}

/// Everything piped into the process; `None` when standard input is a terminal (`$TS` `readStdin` in `main.ts`).
pub(crate) fn read_stdin() -> Option<Vec<u8>> {
    let mut stdin = std::io::stdin();
    // A terminal has no piped input
    if stdin.is_terminal() {
        return None;
    }
    let mut bytes = Vec::new();
    // A read error keeps what arrived, as a closed pipe would
    let _ = stdin.read_to_end(&mut bytes);
    Some(bytes)
}

/// Reads an input argument: a path, or `-` for standard input (`$TS` `readInput`).
pub(crate) fn read_input(fs: &dyn FileSystem, argument: &str) -> Result<Vec<u8>, CliError> {
    // `-` means the piped bytes; a terminal has none, which is a usage error (exit code 2)
    if argument == "-" {
        return read_stdin().ok_or_else(|| CliError::Failed {
            message: "Nothing was piped to standard input.".to_owned(),
            code: EXIT_USAGE,
        });
    }
    let path = Path::new(argument);
    // A missing file is exit code 3
    if fs.stat(path).is_err() {
        return Err(CliError::not_found(format!("File not found: {argument}")));
    }
    fs.read(path).map_err(|e| CliError::failed(e.to_string()))
}

/// The absolute path of an argument, relative to the working directory (`$TS` `context.resolve`, Node `path.resolve`).
pub(crate) fn resolve(path: &str) -> PathBuf {
    let given = Path::new(path);
    // An absolute path stays; a relative one starts at the working directory
    let joined = match std::env::current_dir() {
        Ok(cwd) if !given.is_absolute() => cwd.join(given),
        Ok(_) | Err(_) => given.to_path_buf(),
    };
    clean(&joined)
}

/// The path with `.` and `..` resolved by text alone (no file system access, symlinks are not followed), repeated and
/// trailing separators dropped, and `..` at the root staying at the root (Node `path.resolve`).
fn clean(path: &Path) -> PathBuf {
    let mut cleaned = PathBuf::new();
    // `components()` already drops repeated and trailing separators, so only the dot segments are left to handle
    for component in path.components() {
        // Only the two dot segments change the result; everything else is copied
        match component {
            // `.` names the folder it is in: nothing to add
            Component::CurDir => {}
            // `..` removes the name before it; at a root (or drive) there is none, so it stays there
            Component::ParentDir => {
                // What the path holds so far decides what `..` does
                match cleaned.components().next_back() {
                    Some(Component::Normal(_)) => {
                        cleaned.pop();
                    }
                    Some(Component::RootDir | Component::Prefix(_)) => {}
                    // A relative path (no working directory known) keeps the `..` it cannot resolve
                    _ => cleaned.push(".."),
                }
            }
            // A root, a drive or a name is kept as it is
            Component::Prefix(_) | Component::RootDir | Component::Normal(_) => cleaned.push(component),
        }
    }
    cleaned
}

/// Whether something exists at the path.
pub(crate) fn exists(fs: &dyn FileSystem, path: &Path) -> bool {
    fs.stat(path).is_ok()
}

/// Writes a result file (missing folders are made); a failure names the file.
pub(crate) fn write_output(fs: &dyn FileSystem, path: &Path, bytes: &[u8]) -> Result<(), CliError> {
    fs.write_atomic(path, bytes, false)
        .map_err(|e| CliError::failed(format!("{}: {e}", path.display())))
}
