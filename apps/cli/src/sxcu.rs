//! `sharex sxcu test <file.sxcu> [<input>] [--type <kind>] [--answer …] [--json]`: the test button of the custom uploader window
//! on the command line. Image and file tests upload `<input>` (else the 1×1 sample picture), the text test uploads `<input>`
//! as text (`-` reads it from standard input), URL shortener and sharing tests use `<input>` as the link (else
//! `https://getsharex.com`). Runs in a sandbox: the desktop's settings are not read.
//!
//! Original: `CustomUploaderSettingsForm.TestUploader`. Ported from: `$TS` `apps/cli/src/commands/sxcu.ts` (F-CU-18, FS-09-09, P10-01),
//! over the custom uploader service of the upload feature (`CustomUploaderService::test`).

use crate::Env;
use crate::destinations::{
    ANSWER, Failure, Flag, Flags, answers_of, email_of, exit_code, finish, outputs_json, parse_flags,
    print_json, read_input, read_uploader,
};
use crate::services::{Dialogs, Options, Services};
use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use sx_contracts::cancel::CancelToken;
use sx_feature_upload::custom::{
    CustomUploaderService, EngineResult, TestInput, TestStatus, UploadEngine, UploadRequest,
};
use sx_feature_upload::platform_mega::SystemEntropy;
use sx_feature_upload::{Outcome, Refused, UploadServices};
use sx_sharex_json::Value;
use sx_sxcu::DestinationFlag;

/// The usage of the command (`--help`, and after a usage error).
pub const USAGE: &str = concat!(
    "Usage: sharex sxcu test <file.sxcu> [<input>] [--type image|text|file|shortener|sharing] [--answer <function>:<n>=<value>]... [--json]\n",
    "\n",
    "--type picks the destination to test (default: the first one the file declares). Image and file tests upload <input> (default: a\n",
    "1x1 sample picture); the text test uploads <input> as text (`-` reads standard input); shortener and sharing tests use <input> as the\n",
    "link (default: https://getsharex.com). Prints the URL, or with --json the status, URL, errors and the raw response. Exit 1 on failure.",
);

/// `--type` values and the destination flags they test.
const TYPES: [(&str, DestinationFlag); 5] = [
    ("image", DestinationFlag::ImageUploader),
    ("text", DestinationFlag::TextUploader),
    ("file", DestinationFlag::FileUploader),
    ("shortener", DestinationFlag::UrlShortener),
    ("sharing", DestinationFlag::UrlSharingService),
];

/// Runs the command; the exit code of the finished run.
pub fn run(args: &[String], _env: Env, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let result = execute(args, out, err);
    finish(result, USAGE, err)
}

/// The steps of one test.
fn execute(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> Result<i32, Failure> {
    let flags = parse_flags(args, &[Flag::value("type", Some('t')), ANSWER])?;
    // `test` is the only sub-command
    match flags.positionals.first().map(String::as_str) {
        Some("test") => {}
        Some(other) => return Err(Failure::Usage(format!("Unknown sub-command: {other}."))),
        None => return Err(Failure::Usage("Give a sub-command: test.".to_owned())),
    }
    // The .sxcu is required
    let Some(path) = flags.positionals.get(1) else {
        return Err(Failure::Usage("Give the .sxcu file to test.".to_owned()));
    };
    let input = flags.positionals.get(2).map(String::as_str);
    // 1. Answers, the uploader and the kind to test, all checked before anything is sent
    let options = Options {
        answers: answers_of(&flags)?,
        email: email_of(&flags),
        youtube: None,
    };
    let text = read_uploader(path)?;
    let declared = sx_sxcu::prepare_import(&text, crate::VERSION)
        .map_err(|error| Failure::failed(format!("{path}: {error}")))?
        .destinations;
    let kind = kind_of(flags.text("type"), declared)?;
    // The text test needs text, as the window asks for it
    if kind == DestinationFlag::TextUploader && input.is_none_or(str::is_empty) {
        return Err(Failure::Usage(
            "The text test needs the text to upload (or `-` for standard input).".to_owned(),
        ));
    }
    // 2. The sandbox services; the .sxcu is the only uploader (index 0)
    let services = Services::sandbox(options, &text)?;
    let custom = CustomUploaderService::new(
        services.store.clone(),
        Arc::new(CliEngine {
            engine: services.engine.clone(),
            dialogs: services.dialogs.clone(),
            cancel: services.cancel.clone(),
        }),
        Arc::new(SystemEntropy),
        crate::VERSION,
    );
    // 3. The input of the kind, 4. the test through the service, 5. the report
    let (typed, test_input) = input_of(kind, input)?;
    let base =
        sx_config::default_value("TaskSettings").map_err(|error| Failure::failed(error.to_string()))?;
    let outcome = custom.test(kind, 0, typed.as_deref(), Some(&test_input), &base);
    Ok(report(&flags, kind, &outcome, &services, out, err))
}

/// The destination to test: `--type`, else the first flag of the file (Original: the order of the test buttons).
fn kind_of(type_flag: Option<&str>, declared: u8) -> Result<DestinationFlag, Failure> {
    // No --type: the first destination the file declares
    let Some(wanted) = type_flag else {
        return DestinationFlag::ALL
            .into_iter()
            .find(|flag| declared & flag.bit() != 0)
            // A file that declares no destination has nothing to test
            .ok_or_else(|| {
                Failure::Usage("The .sxcu declares no destination type; give --type.".to_owned())
            });
    };
    // An unknown --type lists the valid ones
    TYPES
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(wanted))
        .map(|(_, flag)| *flag)
        .ok_or_else(|| {
            let names: Vec<&str> = TYPES.iter().map(|(name, _)| *name).collect();
            Failure::Usage(format!("Unknown --type \"{wanted}\": use {}.", names.join(", ")))
        })
}

/// Reads the test input: a file for image / file tests, text (or `-`) for the text test, a link for URL tests.
fn input_of(kind: DestinationFlag, input: Option<&str>) -> Result<(Option<String>, TestInput), Failure> {
    // No input: the service uses its sample picture or link
    let Some(input) = input else {
        return Ok((None, TestInput::default()));
    };
    // One arm per kind of test
    match kind {
        // Image and file tests upload the named file (or the piped bytes)
        DestinationFlag::ImageUploader | DestinationFlag::FileUploader => {
            // Piped bytes have no name of their own
            let name = if input == "-" {
                "stdin".to_owned()
            } else {
                Path::new(input)
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or(input)
                    .to_owned()
            };
            Ok((
                None,
                TestInput {
                    file: Some((read_input(input)?, name)),
                    url: None,
                },
            ))
        }
        // The text test: the argument, or the piped text for `-`
        DestinationFlag::TextUploader => {
            // `-` reads the piped text
            let text = if input == "-" {
                String::from_utf8_lossy(&read_input("-")?).into_owned()
            } else {
                input.to_owned()
            };
            Ok((Some(text), TestInput::default()))
        }
        // The URL tests send the given link
        DestinationFlag::UrlShortener | DestinationFlag::UrlSharingService => Ok((
            None,
            TestInput {
                file: None,
                url: Some(input.to_owned()),
            },
        )),
    }
}

/// Prints the URL (text) or the outcome as one JSON document; errors go to standard error.
fn report(
    flags: &Flags,
    kind: DestinationFlag,
    outcome: &sx_feature_upload::custom::TestOutcome,
    services: &Services,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    // The window's status word and whether the run worked
    let (status, ok) = match outcome.status {
        TestStatus::Completed => ("completed", true),
        TestStatus::Failed => ("failed", false),
        TestStatus::Cancelled => ("cancelled", false),
    };
    // JSON: what the test window shows (status, URL, errors, the raw response)
    if flags.json {
        let mut document = serde_json::Map::new();
        document.insert("ok".to_owned(), ok.into());
        document.insert("kind".to_owned(), kind.name().into());
        document.insert("status".to_owned(), status.into());
        document.insert("url".to_owned(), outcome.url.clone().into());
        document.insert("errors".to_owned(), outcome.errors.clone().into());
        document.insert("responseText".to_owned(), outcome.response_text.clone().into());
        document.insert("outputs".to_owned(), outputs_json(&services.dialogs.outputs()));
        print_json(out, document);
    } else {
        // The URL on standard output; errors for a person to read
        if !outcome.url.is_empty() {
            let _ = writeln!(out, "{}", outcome.url);
        }
        // The errors, one per line
        for error in &outcome.errors {
            let _ = writeln!(err, "{error}");
        }
    }
    exit_code(ok)
}

/// The engine of the test service: the destinations of the upload feature, with the run stopped at once when a prompt has no
/// answer (the engine of the feature itself never stops: its test button has a window to answer in).
struct CliEngine {
    engine: Arc<UploadServices>,
    dialogs: Arc<Dialogs>,
    cancel: CancelToken,
}

impl CliEngine {
    /// What a run gave as the service wants it, or the message of the question that could not be answered.
    fn result(&self, run: Result<Outcome, Refused>) -> Result<EngineResult, String> {
        // A prompt without an answer stopped the run
        if let Some(message) = self.dialogs.failure() {
            return Err(message);
        }
        // One arm per way a run ends
        match run {
            Ok(outcome) => Ok(EngineResult {
                url: outcome.url.unwrap_or_default(),
                errors: outcome.errors,
                response_text: outcome.response.unwrap_or_default(),
            }),
            Err(Refused::NotConfigured) => Err("The custom uploader is not configured.".to_owned()),
            Err(Refused::Cancelled) => Err("The request was stopped.".to_owned()),
        }
    }
}

impl UploadEngine for CliEngine {
    fn upload(&self, request: &UploadRequest<'_>) -> Result<EngineResult, String> {
        // The test runs the custom destination of the data type with the item under test selected
        let id = match request.data_type {
            "image" => "image:CustomImageUploader",
            "text" => "text:CustomTextUploader",
            _ => "file:CustomFileUploader",
        };
        let index = request
            .settings
            .as_object()
            .and_then(|members| members.get("CustomUploaderIndex"))
            .and_then(Value::as_f64)
            .map(|number| number as i64);
        self.result(
            self.engine
                .upload(id, request.file_name, request.bytes, index, &self.cancel),
        )
    }

    fn shorten(&self, url: &str, _settings: &Value) -> Result<EngineResult, String> {
        self.result(
            self.engine
                .link("shortener:CustomURLShortener", url, &self.cancel),
        )
    }

    fn share(&self, url: &str, _settings: &Value) -> Result<EngineResult, String> {
        self.result(
            self.engine
                .link("sharing:CustomURLSharingService", url, &self.cancel),
        )
    }
}
