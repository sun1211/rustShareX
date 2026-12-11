//! `sharex upload <file|url|-> [--uploader <file.sxcu> | --destination <name>] [--workflow <name>] [--text] [--answer …]`:
//! uploads a file, a piece of text or the file behind a URL with the upload engine.
//!
//! Original: `UploadManager.UploadFile/UploadText/UploadURL`. Ported from: `$TS` `apps/cli/src/commands/upload.ts`
//! (F-CU, FS-09-09, F-HK-13, P10-01).
//!
//! - `--uploader`: a `.sxcu` in a sandbox: the desktop's settings are not read, nothing is written;
//! - otherwise the desktop's settings (read only): the default task settings, or those of `--workflow`, and the destination
//!   of the data type, or `--destination`; the secrets of the destinations come from `SHAREX_SECRETS` / `SHAREX_SECRETS_FILE`.
//!
//! `{select}` and `{inputbox}` are answered from `--answer`, else a terminal question, else the upload fails fast;
//! `{outputbox}` text is printed to standard output.

use crate::Env;
use crate::destinations::{
    ANSWER, EMAIL_FLAGS, Failure, Flag, Flags, YOUTUBE_FLAGS, answers_of, apply_window_flags,
    destination_id_for, email_of, finish, override_index, parse_flags, print_report, read_input,
    read_uploader, replaces_problematic_characters, run_report, task_settings_of, upload_destination_of,
    with_destination_id, youtube_of,
};
use crate::services::{Options, Services};
use std::io::Write;
use std::path::Path;
use sx_name_pattern::is_supported_input_url;
use sx_pipeline_plan::{DataType, data_type_by_extension, prepare_upload_file_name};
use sx_platform::net::{HttpClient, HttpOptions, HttpRequest};
use sx_sharex_json::Value;

/// The usage of the command (`--help`, and after a usage error).
pub const USAGE: &str = concat!(
    "Usage: sharex upload <file|url|-> [--uploader <file.sxcu> | --destination <name>] [--workflow <name>] [--text]\n",
    "                     [--answer <function>:<n>=<value>]... [--to <address>] [--subject <text>]\n",
    "                     [--title <text>] [--description <text>] [--privacy Public|Unlisted|Private] [--json]\n",
    "\n",
    "<file> uploads the file, <url> downloads it then uploads it, `-` uploads the piped text, --text uploads the argument itself as text.\n",
    "--uploader uses a .sxcu without reading the desktop's settings. Otherwise the desktop's settings are read (never written): the\n",
    "destination of the data type in the default task settings, or in --workflow (its exact name), or --destination (\"Imgur\", \"Pastebin\",\n",
    "\"Dropbox\"…). Secrets come from SHAREX_SECRETS / SHAREX_SECRETS_FILE. --answer answers the n-th {select} or {inputbox} of a custom\n",
    "uploader (n defaults to 1); without one, a terminal asks and anything else fails. {outputbox} text is printed to standard output.\n",
    "--to / --subject answer the email window, --title / --description / --privacy the YouTube window. The URL is printed (exit 1 on failure).",
);

/// What one upload sends: the bytes, the name the uploader sees and the data type that picks the destination.
struct Payload {
    bytes: Vec<u8>,
    file_name: String,
    data_type: DataType,
}

/// Where the payload goes.
struct Target {
    /// The destination id, `kind:Name`.
    id: String,
    /// The custom uploader a workflow overrides with.
    custom_index: Option<i64>,
    /// The FTP account a workflow overrides with.
    ftp_index: Option<i64>,
    /// `FileUploadReplaceProblematicCharacters` of the task settings.
    replace_problematic: bool,
}

/// Runs the command; the exit code of the finished run.
pub fn run(args: &[String], env: Env, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let result = execute(args, env, out, err);
    finish(result, USAGE, err)
}

/// The flags of the command.
fn spec() -> Vec<Flag> {
    let mut spec = vec![
        Flag::value("uploader", Some('u')),
        Flag::value("destination", Some('d')),
        Flag::value("workflow", Some('w')),
        Flag::switch("text"),
        ANSWER,
    ];
    spec.extend(EMAIL_FLAGS);
    spec.extend(YOUTUBE_FLAGS);
    spec
}

/// The steps of one upload.
fn execute(args: &[String], env: Env, out: &mut dyn Write, err: &mut dyn Write) -> Result<i32, Failure> {
    let flags = parse_flags(args, &spec())?;
    let uploader = flags.text("uploader");
    let destination = flags.text("destination");
    let workflow = flags.text("workflow");
    // An input is required
    let Some(input) = flags.positionals.first() else {
        return Err(Failure::Usage("Give the file, URL or text to upload.".to_owned()));
    };
    // A .sxcu is the destination itself and runs without the desktop's settings: it cannot be combined with the settings' choices
    if uploader.is_some() && (destination.is_some() || workflow.is_some()) {
        return Err(Failure::Usage(
            "--uploader cannot be combined with --destination or --workflow.".to_owned(),
        ));
    }
    // 1. Every --answer (and the YouTube privacy) must parse before anything is sent
    let options = Options {
        answers: answers_of(&flags)?,
        email: email_of(&flags),
        youtube: youtube_of(&flags)?,
    };
    // 2. The custom uploader, when one is given, is read and checked first (a missing file is exit code 3)
    let item = uploader.map(read_uploader).transpose()?;
    // 3. The services: sandbox settings for a .sxcu, the desktop's otherwise
    let services = match &item {
        Some(text) => Services::sandbox(options, text)?,
        None => Services::personal(env, options)?,
    };
    apply_window_flags(&services, &flags);
    // 4. The payload and where it goes
    let payload = payload_of(input, flags.switch("text"), services.http.as_ref())?;
    let target = target_of(&services, &flags, item.is_some(), &payload)?;
    // 5. The upload through the engine
    let file_name = prepare_upload_file_name(&payload.file_name, target.replace_problematic);
    let result = services.engine.upload_overriding(
        &target.id,
        &file_name,
        &payload.bytes,
        (target.custom_index, target.ftp_index),
        &services.cancel,
        None,
    );
    // 6. The report: the output boxes first (text mode prints them at once in `$TS`), then the URL
    let report = run_report(&services, &target.id, result);
    let outputs = services.dialogs.outputs();
    // Text mode prints each output box before the URL; JSON keeps them for the single document
    if !flags.json {
        // One line per output box
        for (_, text) in &outputs {
            let _ = writeln!(out, "{text}");
        }
    }
    Ok(print_report(
        out,
        err,
        &report,
        flags.json,
        vec![
            ("destination", target.id.into()),
            ("outputs", crate::destinations::outputs_json(&outputs)),
        ],
    ))
}

/// The destination of the payload: the sandbox's custom uploader, or the one the settings (and the flags) choose.
fn target_of(
    services: &Services,
    flags: &Flags,
    sandbox: bool,
    payload: &Payload,
) -> Result<Target, Failure> {
    // A .sxcu joins the uploaders list in memory (index 0) and the data type points at it
    if sandbox {
        // The custom uploader of the payload's data type
        let id = match payload.data_type {
            DataType::Image => "image:CustomImageUploader",
            DataType::Text => "text:CustomTextUploader",
            DataType::File => "file:CustomFileUploader",
        };
        // The target is the .sxcu itself
        return Ok(Target {
            id: id.to_owned(),
            custom_index: Some(0),
            ftp_index: None,
            replace_problematic: false,
        });
    }
    let mut settings = task_settings_of(services, flags.text("workflow"))?;
    // --destination replaces the data type's destination of those settings
    if let Some(name) = flags.text("destination") {
        let meta = upload_destination_of(payload.data_type, name)?;
        with_destination_id(&mut settings, payload.data_type, meta.id);
    }
    Ok(Target {
        id: destination_id_for(&settings, payload.data_type, &payload.file_name),
        custom_index: override_index(&settings, "OverrideCustomUploader", "CustomUploaderIndex"),
        ftp_index: override_index(&settings, "OverrideFTP", "FTPIndex"),
        replace_problematic: replaces_problematic_characters(&settings),
    })
}

/// Reads what to upload: text (`--text` or `-`), a URL to download, or a file.
fn payload_of(input: &str, is_text: bool, http: &dyn HttpClient) -> Result<Payload, Failure> {
    // 1. --text: the argument is the text (`-` reads it from standard input)
    if is_text || input == "-" {
        let text = if is_text && input != "-" {
            input.to_owned()
        } else {
            String::from_utf8_lossy(&read_input("-")?).into_owned()
        };
        // Empty text has nothing to upload (Original: UploadText creates no task)
        if text.is_empty() {
            return Err(Failure::failed("There is no text to upload."));
        }
        return Ok(Payload {
            bytes: text.into_bytes(),
            file_name: "text.txt".to_owned(),
            data_type: DataType::Text,
        });
    }
    // 2. A URL: download it, the server's name wins over the URL's (Original: DownloadFromURL)
    if is_supported_input_url(input) {
        return download_of(input, http);
    }
    // 3. A file: its extension decides image, text or file (Original: FindDataType)
    let file_name = Path::new(input)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(input)
        .to_owned();
    Ok(Payload {
        bytes: read_input(input)?,
        data_type: data_type_of(&file_name),
        file_name,
    })
}

/// Original: FindDataType with the default image and text extensions.
fn data_type_of(file_name: &str) -> DataType {
    let advanced = sx_config::default_value("TaskSettingsAdvanced").ok();
    // One of the two extension lists of the default advanced settings
    let list = |key: &str| -> Vec<String> {
        advanced
            .as_ref()
            .and_then(Value::as_object)
            .and_then(|members| members.get(key))
            .and_then(Value::as_array)
            .unwrap_or_default()
            .iter()
            .filter_map(|extension| extension.as_str().map(str::to_owned))
            .collect()
    };
    data_type_by_extension(file_name, &list("ImageExtensions"), &list("TextExtensions"))
}

/// Downloads the file behind a URL; the name is the server's (`Content-Disposition`), else the last segment of the path.
fn download_of(url: &str, http: &dyn HttpClient) -> Result<Payload, Failure> {
    let request = HttpRequest {
        method: "GET".to_owned(),
        url: url.to_owned(),
        headers: Vec::new(),
        body: Vec::new(),
        timeout_ms: None,
        follow_redirects: true,
    };
    // A transport failure is reported like the desktop's "Download failed"
    let response = http
        .request(&request, &HttpOptions::default())
        .map_err(|error| Failure::failed(format!("Download failed: {error}")))?;
    // A failed download stops with the original's message
    if !(200..300).contains(&response.status) {
        return Err(Failure::failed(format!(
            "Download failed: Response status code does not indicate success: {}.",
            response.status
        )));
    }
    let disposition = response
        .headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("content-disposition"))
        .map(|(_, value)| value.as_str());
    // The last path segment of the URL, without the query, percent-decoded (a broken escape keeps the raw segment)
    let path = url.split(['?', '#']).next().unwrap_or_default();
    let segment = path
        .split_once("://")
        .map_or(path, |(_, rest)| rest)
        .split_once('/')
        .map_or("", |(_, path)| path)
        .rsplit('/')
        .next()
        .unwrap_or_default();
    let from_url =
        sx_http_codec::url_encoding::percent_decode(segment).unwrap_or_else(|_| segment.to_owned());
    // An address that ends in a slash has no name at all
    let fallback = if from_url.is_empty() {
        "download".to_owned()
    } else {
        from_url
    };
    // The server's name wins; the URL's segment is the fallback
    let file_name = disposition.and_then(name_from_disposition).unwrap_or(fallback);
    Ok(Payload {
        bytes: response.body,
        data_type: data_type_of(&file_name),
        file_name,
    })
}

/// The value of the parameter `name` of a header (`name="quoted"` or `name=bare`).
fn parameter_of(header: &str, name: &str) -> Option<String> {
    // Every place the name appears; only one followed by `=` is the parameter (`filename*=` is not `filename=`)
    header.match_indices(name).find_map(|(at, _)| {
        let after = header.get(at + name.len()..)?.trim_start();
        let value = after.strip_prefix('=')?.trim_start();
        // A quoted value ends at the closing quote, a bare one at the next `;`
        match value.strip_prefix('"').and_then(|quoted| quoted.split_once('"')) {
            Some((quoted, _)) => Some(quoted.trim().to_owned()),
            None => Some(value.split(';').next().unwrap_or_default().trim().to_owned()),
        }
    })
}

/// The file name from `Content-Disposition` (`filename*=UTF-8''…` wins over `filename=`), if any.
fn name_from_disposition(header: &str) -> Option<String> {
    // The RFC 5987 form first: its name is percent-decoded
    let starred = parameter_of(header, "filename*").and_then(|value| {
        let encoded = value
            .strip_prefix("UTF-8''")
            .or_else(|| value.strip_prefix("utf-8''"))?;
        sx_http_codec::url_encoding::percent_decode(encoded.trim()).ok()
    });
    // Then the plain name; an empty one is no name
    starred
        .or_else(|| parameter_of(header, "filename"))
        .filter(|name| !name.is_empty())
}
