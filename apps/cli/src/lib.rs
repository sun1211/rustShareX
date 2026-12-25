//! The command line of ShareX: `commands`, `inspect`, `config path` over the full catalog, and the verbs of
//! `commands/`.
//!
//! Ported from: `$TS` `apps/cli/src/{cli,main,context}.ts` (exit codes, `--json`, usage errors) and
//! `apps/cli/src/commands/config.ts`. Everything that touches the world arrives through `run`'s arguments, so a
//! command runs the same under test and in a terminal.

mod commands;
mod destinations;
mod secrets;
mod services;
mod usage;

use commands::{
    action, effects, hash, history, image, index, metadata, name, ocr, qr, share, shorten, sxcu, upload,
};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use sx_catalog::{CatalogConfig, all};
use sx_contracts::os::Os;
use sx_feature_auto_capture::{Shot, ShotError, ShotSink};
use sx_feature_recording::ffmpeg::source::Arch;
use sx_feature_settings::SettingsDeps;
use sx_kernel::{Dispatcher, KernelBuilder};
use sx_platform::bundle::Platform;
use sx_platform::fs::Paths;
#[cfg(not(target_os = "macos"))]
use sx_platform::native::shell::files::NativeFileSystem;
use sx_platform::native::shell::paths::NativePaths;
use sx_platform::time::SystemClock;

/// Exit code: success.
pub const EXIT_OK: i32 = 0;
/// Exit code: the command failed.
pub const EXIT_FAILED: i32 = 1;
/// Exit code: the command line is wrong.
pub const EXIT_USAGE: i32 = 2;

/// The version this build reports.
const VERSION: &str = "17.0.0";

/// The commands of this program: name, one-line summary. `commands` and `inspect` come first; the verbs follow in the
/// order `sharex help` lists them in `$TS` (`apps/cli/src/commands/index.ts` `COMMANDS`).
const COMMANDS: &[(&str, &str)] = &[
    ("commands", "List every registered command"),
    ("inspect", "Print the redacted state document"),
    (
        "upload",
        "Upload a file, text or the file behind a URL (custom uploader, destination or workflow)",
    ),
    (
        "shorten",
        "Shorten a URL (configured shortener, --service or a .sxcu)",
    ),
    (
        "share",
        "Share a URL (social share page, Email, Pushbullet or a .sxcu)",
    ),
    (
        "sxcu",
        "Test a custom uploader (.sxcu) like the window's test button",
    ),
    ("action", "Run a configured action (external program) on a file"),
    ("hash", "Calculate the checksum of a file, or compare it"),
    ("name", "Expand a file name pattern"),
    ("effects", "Apply an image effect preset (.sxie) to a picture"),
    (
        "qr",
        "Encode text as a QR code, or decode a QR code from an image",
    ),
    (
        "image",
        "Combine, split, resize, convert, watermark, thumbnail, compare or make icons from images",
    ),
    ("index", "Create a listing of a folder (HTML, text, XML or JSON)"),
    ("metadata", "Show or remove the metadata of a file"),
    ("history", "List or search the upload and capture history"),
    ("ocr", "Recognize the text of an image"),
    ("config", "Show where the settings are kept"),
];

/// Looks up an environment variable.
pub type Env<'a> = &'a dyn Fn(&str) -> Option<String>;

/// Delivers nothing: the command line has no capture pipeline.
struct NoCapture;

impl ShotSink for NoCapture {
    fn deliver(&self, _shot: Shot) -> Result<(), ShotError> {
        Err(ShotError::Deliver)
    }
}

/// The OS this binary was built for, in the contract's terms.
fn current_os() -> Os {
    // Exactly one branch is compiled in.
    if cfg!(target_os = "macos") {
        Os::Macos
    } else if cfg!(target_os = "windows") {
        Os::Windows
    } else {
        Os::Linux
    }
}

/// The personal folder: `SHAREX_PERSONAL_FOLDER`, else `<documents>/ShareX` (the desktop app's default).
fn personal_folder(env: Env, paths: &dyn Paths) -> PathBuf {
    // A non-empty override wins.
    match env("SHAREX_PERSONAL_FOLDER").filter(|v| !v.is_empty()) {
        Some(folder) => PathBuf::from(folder),
        None => paths.documents().join("ShareX"),
    }
}

/// The platform of this program: the native macOS bundle there, native files and paths with `Unsupported` elsewhere.
fn platform(env: Env) -> Result<Platform, String> {
    #[cfg(target_os = "macos")]
    {
        let config = sx_platform::native::platform::NativeConfig {
            user_name: env("USER").unwrap_or_default(),
            secure_service: "ShareX".to_owned(),
            instance_id: "sharex-cli".to_owned(),
            // The command line keeps no history of its own.
            history_db: None,
            // It starts no recording
            guard: None,
        };
        sx_platform::native::platform::platform(&config).map_err(|e| e.to_string())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = env;
        Ok(Platform::unsupported(
            Arc::new(NativeFileSystem),
            Arc::new(NativePaths::detect()),
        ))
    }
}

/// Builds the full catalog into a dispatcher (no start-up work runs: the command line only reads).
fn dispatcher(env: Env, platform: &Platform) -> Result<Dispatcher, String> {
    let personal = personal_folder(env, platform.paths.as_ref());
    let os = current_os();
    let clock = Arc::new(SystemClock);
    let config = CatalogConfig {
        os,
        // The CPU architecture selects the FFmpeg download.
        arch: if cfg!(target_arch = "aarch64") {
            Arch::Arm64
        } else {
            Arch::X64
        },
        version: VERSION.to_owned(),
        path_env: env("PATH").unwrap_or_default(),
        app_folder: std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(Path::to_path_buf)),
        search_path: Vec::new(),
        recovery_folder: personal.join("Recovery"),
        languages: vec!["en".to_owned()],
        settings: SettingsDeps {
            fs: Arc::clone(&platform.fs),
            secrets: Arc::clone(&platform.secure_store),
            policy: Arc::clone(&platform.policy),
            clock: clock.clone(),
            personal: Some(personal.to_string_lossy().into_owned()),
            // The config crate names its own platform enum.
            os: match os {
                Os::Windows => sx_config::platform::Platform::Windows,
                Os::Macos => sx_config::platform::Platform::Macos,
                Os::Linux => sx_config::platform::Platform::Linux,
            },
            application_version: VERSION.to_owned(),
            machine_name: env("HOSTNAME")
                .or_else(|| env("COMPUTERNAME"))
                .unwrap_or_default(),
            is_64_bit: cfg!(target_pointer_width = "64"),
            cipher: None,
            legacy_decryptor: None,
            install_candidates: Vec::new(),
            personal_config: None,
        },
        clock,
        shot_sink: Arc::new(NoCapture),
        capture: sx_feature_capture::CaptureAdapters::headless(),
        video: None,
        tasks: None,
        pin: None,
        viewer: None,
        editor: None,
    };
    let (builder, table) = all(KernelBuilder::new(), platform, config);
    let kernel = builder.build().map_err(|e| e.to_string())?;
    let dispatcher = Dispatcher::new(kernel.registry, kernel.store);
    // Fill the job handler table from the registry, as the app does.
    table.fill_from(dispatcher.registry());
    Ok(dispatcher)
}

/// The help text: usage and the command list.
fn help_text() -> String {
    // Header first, then one aligned line per command, then the footer.
    let mut text = String::from("ShareX command line\n\nUsage: sharex <command> [options]\n\nCommands:\n");
    // One line per command.
    for (name, summary) in COMMANDS {
        text.push_str(&format!("  {name:<10} {summary}\n"));
    }
    text.push_str("\nEvery command accepts --json. Run `sharex <command> --help` for its usage.\n");
    text
}

/// The usage text of one command.
fn usage(name: &str) -> &'static str {
    match name {
        // The verbs keep their usage text with their code
        "upload" => upload::USAGE,
        "shorten" => shorten::USAGE,
        "share" => share::USAGE,
        "sxcu" => sxcu::USAGE,
        "action" => action::USAGE,
        "hash" => hash::USAGE,
        "name" => name::USAGE,
        "effects" => effects::USAGE,
        "qr" => qr::USAGE,
        "image" => image::USAGE,
        "index" => index::USAGE,
        "metadata" => metadata::USAGE,
        "history" => history::USAGE,
        "ocr" => ocr::USAGE,
        "commands" => "Usage: sharex commands [--json]\n\nOne line per registered command (id).",
        "inspect" => "Usage: sharex inspect\n\nPrints the `state.inspect` document as JSON.",
        _ => {
            "Usage: sharex config path [--json]\n\nThe folder comes from SHAREX_PERSONAL_FOLDER, else <documents>/ShareX."
        }
    }
}

/// Runs one command line and returns the exit code; output goes to `out` and `err`.
pub fn run(args: &[String], env: Env, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    // No command at all is a usage error.
    let Some(name) = args.first().map(String::as_str) else {
        // No command is a usage error, but the list still helps.
        let _ = out.write_all(help_text().as_bytes());
        // Still print the list, it helps.
        return EXIT_USAGE;
    };
    // Help asks for the list and is a success.
    if matches!(name, "help" | "--help" | "-h") {
        let _ = out.write_all(help_text().as_bytes());
        return EXIT_OK;
    }
    // An unknown command is a usage error.
    if !COMMANDS.iter().any(|(n, _)| *n == name) {
        let _ = write!(err, "Unknown command: {name}\n\n{}", help_text());
        return EXIT_USAGE;
    }
    let rest = &args[1..];
    // Per-command help prints its usage.
    if rest.iter().any(|a| a == "--help" || a == "-h") {
        let _ = writeln!(out, "{}", usage(name));
        return EXIT_OK;
    }
    // Every verb parses its own flags and returns its outcome as a `CliResult` (usage 2, failed 1, missing input 3)
    let verb = match name {
        "upload" => Some(upload::run(rest, env, out, err)),
        "shorten" => Some(shorten::run(rest, env, out, err)),
        "share" => Some(share::run(rest, env, out, err)),
        "sxcu" => Some(sxcu::run(rest, out, err)),
        "action" => Some(action::run(rest, env, out)),
        "hash" => Some(hash::run(rest, out)),
        "name" => Some(name::run(rest, out)),
        "effects" => Some(effects::run(rest, out)),
        "qr" => Some(qr::run(rest, out)),
        "image" => Some(image::run(rest, out)),
        "index" => Some(index::run(rest, out)),
        "metadata" => Some(metadata::run(rest, out)),
        "history" => Some(history::run(rest, env, out)),
        "ocr" => Some(ocr::run(rest, env, out, err)),
        _ => None,
    };
    // A verb has run: the one mapping from its outcome to the exit code and the message on standard error
    if let Some(result) = verb {
        return usage::report(result, usage(name), err);
    }
    // `--json` is the only flag; every other flag is a usage error with the command's usage.
    let json = rest.iter().any(|a| a == "--json");
    let positionals: Vec<&str> = rest
        .iter()
        .map(String::as_str)
        .filter(|a| *a != "--json")
        .collect();
    // An unknown flag is a usage error.
    if let Some(bad) = positionals.iter().find(|a| a.starts_with('-')) {
        let _ = write!(err, "Unknown option: {bad}\n\n{}\n", usage(name));
        // The usage follows the message.
        return EXIT_USAGE;
    }
    // Route by command name and positional arguments.
    match (name, positionals.as_slice()) {
        ("config", ["path"]) => config_path(env, json, out),
        ("config", _) => {
            let _ = write!(err, "Use `config path`.\n\n{}\n", usage(name));
            EXIT_USAGE
        }
        (_, [extra, ..]) => {
            let _ = write!(err, "Unexpected argument: {extra}\n\n{}\n", usage(name));
            EXIT_USAGE
        }
        ("commands", []) => with_dispatcher(env, err, |d| list_commands(d, json, out)),
        _ => with_dispatcher(env, err, |d| {
            let _ = writeln!(
                out,
                "{}",
                serde_json::to_string_pretty(&d.view().inspect()).unwrap_or_default()
            );
            EXIT_OK
        }),
    }
}

/// Builds the dispatcher and runs `f`; a build failure is exit code 1.
fn with_dispatcher(env: Env, err: &mut dyn Write, f: impl FnOnce(&Dispatcher) -> i32) -> i32 {
    // A build failure is a failed run, not a panic.
    match platform(env).and_then(|p| dispatcher(env, &p)) {
        Ok(d) => f(&d),
        Err(message) => {
            let _ = writeln!(err, "The catalog failed to build: {message}");
            EXIT_FAILED
        }
    }
}

/// `commands`: one line per command id, or a JSON array with `--json`.
fn list_commands(d: &Dispatcher, json: bool, out: &mut dyn Write) -> i32 {
    let infos = d.registry().commands(None);
    // JSON carries the owning feature too.
    if json {
        let rows: Vec<_> = infos
            .iter()
            .map(|c| serde_json::json!({ "id": c.id, "feature": c.feature }))
            .collect();
        let _ = writeln!(out, "{}", serde_json::to_string_pretty(&rows).unwrap_or_default());
    } else {
        // One id per line.
        for c in &infos {
            let _ = writeln!(out, "{}", c.id);
        }
    }
    EXIT_OK
}

/// `config path`: the personal folder, with whether it exists under `--json`.
fn config_path(env: Env, json: bool, out: &mut dyn Write) -> i32 {
    // Only the paths are needed, so no other backend starts for this command.
    let folder = personal_folder(env, &NativePaths::detect());
    // JSON adds whether the folder exists; text prints only the path.
    if json {
        let doc =
            serde_json::json!({ "personalFolder": folder.to_string_lossy(), "exists": folder.exists() });
        let _ = writeln!(out, "{}", serde_json::to_string_pretty(&doc).unwrap_or_default());
    } else {
        let _ = writeln!(out, "{}", folder.display());
    }
    EXIT_OK
}
