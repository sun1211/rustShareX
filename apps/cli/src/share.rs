//! `sharex share <url> [--service <name> | --uploader <file.sxcu>] [--workflow <name>] [--to <address>] [--subject <text>] [--json]`:
//! shares a URL with the upload engine, as the "Share URL" task does. A social site's share page is printed instead of opened in
//! a browser; Email sends the address (the email window answered by `--to` / `--subject`); a `.sxcu` URL sharing service given
//! with `--uploader` runs in a sandbox.
//!
//! Original: `UploadManager.ShareURL`. Ported from: `$TS` `apps/cli/src/commands/share.ts` (F-UP-18, F-DST-066..078, P10-01).

use crate::Env;
use crate::destinations::{
    ANSWER, EMAIL_FLAGS, Failure, Flag, answers_of, apply_window_flags, destination_of_kind, email_of,
    exit_code, finish, outputs_json, parse_flags, print_json, read_uploader, run_report, task_settings_of,
};
use crate::services::{Options, Services};
use std::io::Write;
use sx_uploaders::types::UploaderKind;

/// The usage of the command (`--help`, and after a usage error).
pub const USAGE: &str = concat!(
    "Usage: sharex share <url> [--service <name> | --uploader <file.sxcu>] [--workflow <name>] [--to <address>] [--subject <text>]\n",
    "                    [--answer <function>:<n>=<value>]... [--json]\n",
    "\n",
    "The sharing service is the one of the desktop's default task settings (or of --workflow), or --service (\"Reddit\", \"Email\"…), or\n",
    "the URL sharing service of a .sxcu (--uploader, the desktop's settings are then not read). A social site's share page is printed\n",
    "instead of opened; Email needs --to (or a remembered recipient) and sends the URL. Exit 1 on failure.",
);

/// Runs the command; the exit code of the finished run.
pub fn run(args: &[String], env: Env, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let result = execute(args, env, out, err);
    finish(result, USAGE, err)
}

/// The steps of one share.
fn execute(args: &[String], env: Env, out: &mut dyn Write, err: &mut dyn Write) -> Result<i32, Failure> {
    let mut spec = vec![
        Flag::value("service", Some('s')),
        Flag::value("uploader", Some('u')),
        Flag::value("workflow", Some('w')),
        ANSWER,
    ];
    spec.extend(EMAIL_FLAGS);
    let flags = parse_flags(args, &spec)?;
    let service = flags.text("service");
    let uploader = flags.text("uploader");
    let workflow = flags.text("workflow");
    // A URL is required (Original: ShareURL ignores an empty one)
    let Some(url) = flags.positionals.first().filter(|url| !url.trim().is_empty()) else {
        return Err(Failure::Usage("Give the URL to share.".to_owned()));
    };
    // A .sxcu runs without the desktop's settings: it cannot be combined with the settings' choices
    if uploader.is_some() && (service.is_some() || workflow.is_some()) {
        return Err(Failure::Usage(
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
    // 2. The services (sandbox for a .sxcu); the email window answers from --to / --subject
    let services = match &item {
        Some(text) => Services::sandbox(options, text)?,
        None => Services::personal(env, options)?,
    };
    apply_window_flags(&services, &flags);
    // 3. The sharing service: the .sxcu in memory, else the settings' one replaced by --service
    let name = match (&item, service) {
        (Some(_), _) => "CustomURLSharingService".to_owned(),
        (None, Some(wanted)) => destination_of_kind(UploaderKind::Sharing, wanted)?
            .name
            .to_owned(),
        (None, None) => sharing_service_of(&services, workflow)?,
    };
    // 4. Share; a refusal (no recipient, no settings) is reported like a result error
    let id = format!("sharing:{name}");
    let result = services.engine.link(&id, url, &services.cancel);
    let report = run_report(&services, &id, result);
    let opened = services.opened.pages();
    // JSON: the report, the pages to open and the extras
    if flags.json {
        let mut document = report.to_json();
        document.insert("opened".to_owned(), opened.into());
        document.insert("service".to_owned(), name.into());
        document.insert("outputs".to_owned(), outputs_json(&services.dialogs.outputs()));
        print_json(out, document);
    } else {
        // The pages a browser would have opened, one per line; the errors go to standard error
        for page in &opened {
            let _ = writeln!(out, "{page}");
        }
        // The errors, one per line
        for error in &report.errors {
            let _ = writeln!(err, "{error}");
        }
    }
    Ok(exit_code(report.ok))
}

/// The URL sharing service of the settings' task settings (the default ones, or those of the workflow).
fn sharing_service_of(services: &Services, workflow: Option<&str>) -> Result<String, Failure> {
    let settings = task_settings_of(services, workflow)?;
    Ok(settings
        .as_object()
        .and_then(|members| members.get("URLSharingServiceDestination"))
        .and_then(sx_sharex_json::Value::as_str)
        .unwrap_or_default()
        .to_owned())
}
