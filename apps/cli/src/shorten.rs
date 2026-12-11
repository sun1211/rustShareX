//! `sharex shorten <url> [--service <name> | --uploader <file.sxcu>] [--workflow <name>] [--answer …] [--json]`: shortens a URL
//! with the upload engine, as the "Shorten URL" task does.
//!
//! Original: `UploadManager.ShortenURL`. Ported from: `$TS` `apps/cli/src/commands/shorten.ts` (F-UP-17, F-DST-052..065, P10-01).
//! The shortener is the default task settings' (or `--workflow`'s) URL shortener, `--service`, or a `.sxcu` URL shortener
//! given with `--uploader` (sandbox).

use crate::Env;
use crate::destinations::{
    ANSWER, answers_of, destination_of_kind, email_of, outputs_json, print_report, read_uploader, run_report,
    task_settings_of,
};
use crate::services::{Options, Services};
use crate::usage::{CliError, CliResult, Flag, parse};
use std::io::Write;
use sx_uploaders::types::UploaderKind;

/// The usage of the command (`--help`, and after a usage error).
pub const USAGE: &str = concat!(
    "Usage: sharex shorten <url> [--service <name> | --uploader <file.sxcu>] [--workflow <name>] [--answer <function>:<n>=<value>]... [--json]\n",
    "\n",
    "The shortener is the one of the desktop's default task settings (or of --workflow), or --service (\"is.gd\", \"bitly\", \"YOURLS\"…),\n",
    "or the URL shortener of a .sxcu (--uploader, the desktop's settings are then not read). The short URL is printed (exit 1 on failure).",
);

/// The steps of one shortening.
pub fn run(args: &[String], env: Env, out: &mut dyn Write, err: &mut dyn Write) -> CliResult {
    let spec = [
        Flag::value("service", Some('s')),
        Flag::value("uploader", Some('u')),
        Flag::value("workflow", Some('w')),
        ANSWER,
    ];
    let flags = parse(args, &spec)?;
    let service = flags.value("service");
    let uploader = flags.value("uploader");
    let workflow = flags.value("workflow");
    // A URL is required (Original: ShortenURL ignores an empty one)
    let Some(url) = flags.positionals.first().filter(|url| !url.trim().is_empty()) else {
        return Err(CliError::Usage("Give the URL to shorten.".to_owned()));
    };
    // A .sxcu runs without the desktop's settings: it cannot be combined with the settings' choices
    if uploader.is_some() && (service.is_some() || workflow.is_some()) {
        return Err(CliError::Usage(
            "--uploader cannot be combined with --service or --workflow.".to_owned(),
        ));
    }
    // 1. Answers and the custom uploader, checked before anything is sent
    let options = Options {
        answers: answers_of(&flags)?,
        email: email_of(&flags),
        youtube: None,
    };
    let item = uploader.map(read_uploader).transpose()?;
    // 2. The services (sandbox for a .sxcu)
    let services = match &item {
        Some(text) => Services::sandbox(options, text)?,
        None => Services::personal(env, options)?,
    };
    // 3. The shortener: the .sxcu in memory, else the settings' one replaced by --service
    let name = match (&item, service) {
        (Some(_), _) => "CustomURLShortener".to_owned(),
        (None, Some(wanted)) => destination_of_kind(UploaderKind::Shortener, wanted)?
            .name
            .to_owned(),
        (None, None) => shortener_of(&services, workflow)?,
    };
    // 4. Shorten; a refusal is reported like a result error
    let id = format!("shortener:{name}");
    let result = services.engine.link(&id, url, &services.cancel);
    let report = run_report(&services, &id, result);
    Ok(print_report(
        out,
        err,
        &report,
        flags.json(),
        vec![
            ("service", name.into()),
            ("outputs", outputs_json(&services.dialogs.outputs())),
        ],
    ))
}

/// The URL shortener of the settings' task settings (the default ones, or those of the workflow).
fn shortener_of(services: &Services, workflow: Option<&str>) -> Result<String, CliError> {
    let settings = task_settings_of(services, workflow)?;
    Ok(settings
        .as_object()
        .and_then(|members| members.get("URLShortenerDestination"))
        .and_then(sx_sharex_json::Value::as_str)
        .unwrap_or_default()
        .to_owned())
}
