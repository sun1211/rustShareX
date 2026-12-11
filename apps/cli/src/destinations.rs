//! What the network verbs (`upload`, `shorten`, `share`, `sxcu test`) share: the answers of the custom uploader prompts
//! and of the email and YouTube windows, the choice of the destination, and how a result is printed. The flag parser,
//! the errors and the exit codes are the shared `usage` module's.
//!
//! Original: none. Ported from: `$TS` `apps/cli/src/destinations.ts`.
//! The choices themselves are the libraries': the registry (`sx_uploaders::registry`), the effective task settings
//! (`sx_config::task::effective`) and the destination selection (`sx_pipeline_plan`).

use crate::services::Services;
use crate::usage::{Args, CliError, Flag, print_json, read_input};
use crate::{EXIT_FAILED, EXIT_OK};
use std::io::Write;
use sx_config::task::effective::resolve_effective_task_settings;
use sx_config::workflows::hotkey::workflows_of;
use sx_config::workflows::list::find_workflow_by_description;
use sx_feature_upload::{Outcome, Refused};
use sx_pipeline_plan::{
    DataType, DestinationChoices, UploadServiceChoice, UploaderFilterRule, select_upload_service,
};
use sx_platform::native::shell::files::NativeFileSystem;
use sx_sharex_json::Value;
use sx_uploaders::registry::{UPLOADER_META, UploaderMeta, resolve_filter_destination, uploader_meta};
use sx_uploaders::types::UploaderKind;

/// `--answer <function>:<n>=<value>`, repeatable: the answers of `{select}` and `{inputbox}`.
pub const ANSWER: Flag = Flag::value("answer", Some('a'));

/// The flags of the email window (`--to`, `--subject`).
pub const EMAIL_FLAGS: [Flag; 2] = [Flag::value("to", None), Flag::value("subject", None)];

/// The flags of the YouTube options window.
pub const YOUTUBE_FLAGS: [Flag; 3] = [
    Flag::value("title", None),
    Flag::value("description", None),
    Flag::value("privacy", None),
];

/// The interactive functions an answer can be given for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Function {
    /// `{select:a|b}`.
    Select,
    /// `{inputbox:title|text}` (also written `{prompt:…}`).
    InputBox,
}

impl Function {
    /// The name the messages use.
    pub fn name(self) -> &'static str {
        match self {
            Function::Select => "select",
            Function::InputBox => "inputbox",
        }
    }
}

/// One `--answer` flag: the function, which occurrence of it (1-based) and the value.
pub struct Answer {
    /// Which function it answers.
    pub function: Function,
    /// Which occurrence of it (the first `{select}` of the uploader is 1).
    pub occurrence: u32,
    /// The answer.
    pub value: String,
}

/// Parses `select:1=b`, `inputbox=text` or `prompt:2=x` (occurrence 1 when omitted); `None` for anything else.
fn parse_answer(flag: &str) -> Option<Answer> {
    // The value starts after the first "=", so it may itself contain "="
    let (head, value) = flag.split_once('=')?;
    // Matches "<function>" or "<function>:<n>" before the "=" (any letter case)
    let (name, number) = match head.trim().split_once(':') {
        Some((name, number)) => (name, Some(number)),
        None => (head.trim(), None),
    };
    // `prompt` is the alias of `inputbox` (Original: CustomUploaderFunctionInputBox.Aliases)
    let function = match name.to_ascii_lowercase().as_str() {
        "select" => Function::Select,
        "inputbox" | "prompt" => Function::InputBox,
        // Any other function cannot be answered (`outputbox` only shows text)
        _ => return None,
    };
    // A malformed occurrence refuses the flag; none means the first
    let occurrence = match number {
        None => 1,
        Some(digits) if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) => {
            digits.parse().ok()?
        }
        // Anything but digits after the colon is malformed
        Some(_) => return None,
    };
    // Occurrences count from 1
    if occurrence < 1 {
        return None;
    }
    Some(Answer {
        function,
        occurrence,
        value: value.to_owned(),
    })
}

/// Parses every `--answer`; a malformed one is a usage error naming it.
pub fn answers_of(flags: &Args) -> Result<Vec<Answer>, CliError> {
    flags
        .all("answer")
        .into_iter()
        .map(|flag| {
            // Not `<function>:<n>=<value>` for select / inputbox / prompt
            parse_answer(flag).ok_or_else(|| {
                CliError::Usage(format!(
                    "Invalid --answer \"{flag}\": use select:<n>=<value> or inputbox:<n>=<value>."
                ))
            })
        })
        .collect()
}

/// The email window's answers from `--to` / `--subject` (only the given ones).
pub struct EmailAnswers {
    /// The recipient.
    pub to: Option<String>,
    /// The subject.
    pub subject: Option<String>,
}

/// The email window answered from the flags.
pub fn email_of(flags: &Args) -> EmailAnswers {
    EmailAnswers {
        to: flags.value("to").map(str::to_owned),
        subject: flags.value("subject").map(str::to_owned),
    }
}

/// The YouTube window's answers from `--title` / `--description` / `--privacy`.
pub struct YouTubeAnswers {
    /// The video title.
    pub title: Option<String>,
    /// The description.
    pub description: Option<String>,
    /// The privacy, spelled as the window knows it (`Public`, `Unlisted`, `Private`).
    pub privacy: Option<&'static str>,
}

/// The YouTube privacy of a flag (any letter case), or `None` when it is not Public / Unlisted / Private.
pub fn parse_youtube_privacy(value: &str) -> Option<&'static str> {
    ["Public", "Unlisted", "Private"]
        .into_iter()
        .find(|name| name.eq_ignore_ascii_case(value.trim()))
}

/// The YouTube window answered from the flags; `None` when no YouTube flag is given (the saved settings are used as they are).
pub fn youtube_of(flags: &Args) -> Result<Option<YouTubeAnswers>, CliError> {
    let title = flags.value("title");
    let description = flags.value("description");
    let privacy = flags.value("privacy");
    // No YouTube flag: the upload uses the saved YouTube settings as they are
    if title.is_none() && description.is_none() && privacy.is_none() {
        return Ok(None);
    }
    // A privacy YouTube does not know is a mistake in the command line, caught before anything is sent
    let privacy = match privacy {
        None => None,
        Some(given) => Some(parse_youtube_privacy(given).ok_or_else(|| {
            CliError::Usage(format!(
                "Invalid --privacy \"{given}\": use Public, Unlisted or Private."
            ))
        })?),
    };
    Ok(Some(YouTubeAnswers {
        title: title.map(str::to_owned),
        description: description.map(str::to_owned),
        privacy,
    }))
}

/// Reads and checks a `.sxcu` named on the command line (Original: the same checks as the import); its text.
pub fn read_uploader(path: &str) -> Result<String, CliError> {
    let text = String::from_utf8_lossy(&read_input(&NativeFileSystem, path)?).into_owned();
    // Not JSON, or a file the original refuses
    sx_sxcu::prepare_import(&text, crate::VERSION)
        .map_err(|error| CliError::failed(format!("{path}: {error}")))?;
    Ok(text)
}

/// The task settings of the run: the named workflow's (with the default sections filled in, Original: GetSafeTaskSettings),
/// else the application's default task settings.
pub fn task_settings_of(services: &Services, workflow: Option<&str>) -> Result<Value, CliError> {
    let defaults = services
        .application
        .as_object()
        .and_then(|object| object.get("DefaultTaskSettings"))
        .cloned()
        .unwrap_or(Value::Null);
    // No workflow: the application's default task settings
    let Some(description) = workflow else {
        return Ok(defaults);
    };
    let hotkeys = services.hotkeys()?;
    let found = find_workflow_by_description(workflows_of(&hotkeys), description)
        .and_then(|found| found.as_object())
        .and_then(|object| object.get("TaskSettings"))
        .filter(|task| !task.is_null());
    // The description must match a workflow exactly, as the hotkey list shows it
    match found {
        Some(task) => Ok(resolve_effective_task_settings(task, &defaults)),
        None => Err(CliError::Usage(format!(
            "No workflow is named \"{description}\"."
        ))),
    }
}

/// Matches a destination by its settings name or its label, ignoring case ("Imgur", "GitHub Gist", "Gist").
fn is_named(meta: &UploaderMeta, name: &str) -> bool {
    meta.name.eq_ignore_ascii_case(name) || meta.label.eq_ignore_ascii_case(name)
}

/// The destination of one kind (shortener or sharing service) with this name, or a usage error listing the names of the kind.
pub fn destination_of_kind(kind: UploaderKind, name: &str) -> Result<&'static UploaderMeta, CliError> {
    // An unknown name lists the valid ones
    UPLOADER_META
        .iter()
        .find(|meta| meta.kind == kind && is_named(meta, name))
        .ok_or_else(|| {
            let valid: Vec<&str> = UPLOADER_META
                .iter()
                .filter(|meta| meta.kind == kind)
                .map(|meta| meta.name)
                .collect();
            CliError::Usage(format!(
                "Unknown {} destination \"{name}\". Use one of: {}.",
                kind.name(),
                valid.join(", ")
            ))
        })
}

/// The kind of destination that takes a data type of its own.
fn kind_of(data_type: DataType) -> UploaderKind {
    match data_type {
        DataType::Image => UploaderKind::Image,
        DataType::Text => UploaderKind::Text,
        DataType::File => UploaderKind::File,
    }
}

/// `--destination` of an upload: a host of the data type's own kind, else a file host (Original: the destination menus of the task settings).
pub fn upload_destination_of(data_type: DataType, name: &str) -> Result<&'static UploaderMeta, CliError> {
    let own_kind = kind_of(data_type);
    // The data type's own kind wins ("Pastebin" for text); the "FileUploader" redirects are not destinations
    let own = UPLOADER_META
        .iter()
        .find(|meta| meta.kind == own_kind && !meta.redirect && is_named(meta, name));
    // Any data type can go to a file host ("Dropbox" for an image)
    let file = UPLOADER_META
        .iter()
        .find(|meta| meta.kind == UploaderKind::File && is_named(meta, name));
    // Neither: the usage lists the hosts this data type can use
    own.or(file).ok_or_else(|| {
        let valid: Vec<&str> = UPLOADER_META
            .iter()
            .filter(|meta| (meta.kind == own_kind && !meta.redirect) || meta.kind == UploaderKind::File)
            .map(|meta| meta.name)
            .collect();
        CliError::Usage(format!(
            "Unknown {} destination \"{name}\". Use one of: {}.",
            own_kind.name(),
            valid.join(", ")
        ))
    })
}

/// Replaces one member of the task settings.
fn set_member(settings: &mut Value, key: &str, value: &str) {
    // Only an object has members
    if let Some(object) = settings.as_object_mut() {
        object.insert(key, Value::String(value.to_owned()));
    }
}

/// The task settings with one destination replaced (`kind:Name`).
pub fn with_destination_id(settings: &mut Value, data_type: DataType, id: &str) {
    let (kind, name) = id.split_once(':').unwrap_or(("file", id));
    // Image and text hosts replace their own destination; file hosts the file destination of the data type
    match (kind, data_type) {
        ("image", _) => set_member(settings, "ImageDestination", name),
        ("text", _) => set_member(settings, "TextDestination", name),
        (_, DataType::Image) => {
            set_member(settings, "ImageDestination", "FileUploader");
            set_member(settings, "ImageFileDestination", name);
        }
        (_, DataType::Text) => {
            set_member(settings, "TextDestination", "FileUploader");
            set_member(settings, "TextFileDestination", name);
        }
        (_, DataType::File) => set_member(settings, "FileDestination", name),
    }
}

/// A text member of the task settings.
fn text_of(settings: &Value, key: &str) -> String {
    settings
        .as_object()
        .and_then(|object| object.get(key))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// A member of the upload section of the task settings.
fn upload_member<'a>(settings: &'a Value, key: &str) -> Option<&'a Value> {
    settings.as_object()?.get("UploadSettings")?.as_object()?.get(key)
}

/// The uploader filters of the task settings, each naming a destination that exists (the original skips unknown names).
fn filters_of(settings: &Value) -> Vec<UploaderFilterRule> {
    // Each filter names its uploader and the extensions it takes (`UploadSettings.UploaderFilters`)
    let list = upload_member(settings, "UploaderFilters").and_then(Value::as_array);
    list.unwrap_or_default()
        .iter()
        .filter_map(|filter| {
            let uploader = text_of(filter, "Uploader");
            let meta = resolve_filter_destination(Some(&uploader))?;
            let extensions = filter
                .as_object()
                .and_then(|object| object.get("Extensions"))
                .and_then(Value::as_array)
                .unwrap_or_default()
                .iter()
                .filter_map(|extension| extension.as_str().map(str::to_owned))
                .collect();
            Some(UploaderFilterRule {
                extensions,
                service: meta.id.to_owned(),
            })
        })
        .collect()
}

/// The destination id an upload of this data would use: a filter wins, then the data type's own destination, then the
/// file destination (also behind "File uploader").
pub fn destination_id_for(settings: &Value, data_type: DataType, file_name: &str) -> String {
    let destinations = DestinationChoices {
        image_destination: text_of(settings, "ImageDestination"),
        text_destination: text_of(settings, "TextDestination"),
        image_file_destination: text_of(settings, "ImageFileDestination"),
        text_file_destination: text_of(settings, "TextFileDestination"),
        file_destination: text_of(settings, "FileDestination"),
    };
    // The id by the kind of setting that chose
    match select_upload_service(data_type, file_name, &filters_of(settings), &destinations) {
        UploadServiceChoice::Filter(id) => id,
        UploadServiceChoice::Image(name) => format!("image:{name}"),
        UploadServiceChoice::Text(name) => format!("text:{name}"),
        UploadServiceChoice::File(name) => format!("file:{name}"),
    }
}

/// The index a workflow overrides with (`OverrideFTP` + `FTPIndex`, `OverrideCustomUploader` + `CustomUploaderIndex`).
pub fn override_index(settings: &Value, flag: &str, index: &str) -> Option<i64> {
    let member = |key: &str| settings.as_object().and_then(|object| object.get(key));
    // Only a workflow that turned the override on has an index
    if member(flag).and_then(Value::as_bool) != Some(true) {
        return None;
    }
    member(index).and_then(Value::as_f64).map(|number| number as i64)
}

/// Whether the task settings replace problematic characters of the uploaded file name.
pub fn replaces_problematic_characters(settings: &Value) -> bool {
    upload_member(settings, "FileUploadReplaceProblematicCharacters")
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

/// What a command prints about a result: the URLs and the errors.
pub struct Report {
    /// The run worked.
    pub ok: bool,
    /// The link.
    pub url: String,
    /// The thumbnail link.
    pub thumbnail_url: String,
    /// The deletion link.
    pub deletion_url: String,
    /// The error texts (warnings beside a link too).
    pub errors: Vec<String>,
}

impl Report {
    /// A run that failed with one message.
    pub fn failed(message: impl Into<String>) -> Self {
        Self {
            ok: false,
            url: String::new(),
            thumbnail_url: String::new(),
            deletion_url: String::new(),
            errors: vec![message.into()],
        }
    }

    /// The members every JSON document of a result has.
    pub fn to_json(&self) -> serde_json::Map<String, serde_json::Value> {
        // The members in the order the `$TS` report has them
        let mut document = serde_json::Map::new();
        document.insert("ok".to_owned(), self.ok.into());
        document.insert("url".to_owned(), self.url.clone().into());
        document.insert("thumbnailUrl".to_owned(), self.thumbnail_url.clone().into());
        document.insert("deletionUrl".to_owned(), self.deletion_url.clone().into());
        document.insert("errors".to_owned(), self.errors.clone().into());
        document
    }
}

/// Original: `UploadResult.IsError` plus the pipeline's "URL is empty." gate (flow 08 §6).
pub fn report_of(outcome: &Outcome) -> Report {
    let url = outcome.url.clone().unwrap_or_default();
    let mut errors = outcome.errors.clone();
    // IsError: errors were collected and either no URL is expected or none came back (errors beside a URL are warnings)
    let is_error = !errors.is_empty() && (!outcome.url_expected || url.is_empty());
    // No error, but the expected URL is missing: the pipeline's own failure
    let missing_url = !is_error && outcome.url_expected && url.is_empty();
    // The missing URL is reported like an error
    if missing_url {
        errors.push("URL is empty.".to_owned());
    }
    Report {
        ok: !is_error && !missing_url,
        url,
        thumbnail_url: outcome.thumbnail_url.clone().unwrap_or_default(),
        deletion_url: outcome.deletion_url.clone().unwrap_or_default(),
        errors,
    }
}

/// The message of a destination whose settings are not complete (Original: GetInvalidConfigResult).
fn missing_config(id: &str) -> String {
    let label = uploader_meta(id).map_or(id, |meta| meta.label);
    format!(
        "{label} configuration is invalid or missing. Please check Destination settings window to configure it."
    )
}

/// The report of one run of the destination `id`: what it gave, or why it did not run.
pub fn run_report(services: &Services, id: &str, result: Result<Outcome, Refused>) -> Report {
    // A prompt that could not be answered stopped the run: its message is the error
    if let Some(message) = services.dialogs.failure() {
        return Report::failed(message);
    }
    // One arm per way a run ends
    match result {
        Ok(outcome) => report_of(&outcome),
        Err(Refused::NotConfigured) => Report::failed(missing_config(id)),
        Err(Refused::Cancelled) => Report::failed("The request was stopped."),
    }
}

/// The output boxes of a run as the JSON array of the documents.
pub fn outputs_json(outputs: &[(String, String)]) -> serde_json::Value {
    outputs
        .iter()
        .map(|(title, text)| serde_json::json!({ "title": title, "text": text }))
        .collect()
}

/// Prints a result: one JSON document with `extra` joined in, or the URL on standard output and the errors on standard error.
pub fn print_report(
    out: &mut dyn Write,
    err: &mut dyn Write,
    report: &Report,
    json: bool,
    extra: Vec<(&str, serde_json::Value)>,
) -> i32 {
    // JSON is one document with the URLs, the errors and the extras
    if json {
        let mut document = report.to_json();
        // The extras (destination, service, output boxes…) join the report
        for (key, value) in extra {
            document.insert(key.to_owned(), value);
        }
        print_json(out, &serde_json::Value::Object(document));
    } else {
        // The URL goes to standard output; errors (or the warnings beside a URL) to standard error
        if report.ok && !report.url.is_empty() {
            let _ = writeln!(out, "{}", report.url);
        }
        // Every error, for a person to read
        for error in &report.errors {
            let _ = writeln!(err, "{error}");
        }
    }
    // The exit code follows the result
    exit_code(report.ok)
}

/// The exit code of a run: 0 when it worked, 1 when it failed.
pub fn exit_code(ok: bool) -> i32 {
    // A failed run exits 1
    if ok { EXIT_OK } else { EXIT_FAILED }
}

/// Makes the windows answer from the flags (in memory only, never saved): `--to` must win over the automatic recipient
/// (Original: EmailAutomaticSend skips the window), and a YouTube flag must reach the options window (Original: YouTubeShowDialog).
pub fn apply_window_flags(services: &Services, flags: &Args) {
    // A recipient on the command line replaces the automatic one
    if flags.value("to").is_some() {
        services.set_uploader_switch("EmailAutomaticSend", false);
    }
    // Any YouTube flag opens the (answered) options window
    if ["title", "description", "privacy"]
        .iter()
        .any(|name| flags.value(name).is_some())
    {
        services.set_uploader_switch("YouTubeShowDialog", true);
    }
}
