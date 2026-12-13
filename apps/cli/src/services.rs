//! The upload engine of the network verbs (`upload`, `shorten`, `share`, `sxcu test`), composed over the platform's
//! network clients the way the desktop composes it. Two kinds of settings:
//!
//! - sandbox: nothing is read from the personal folder; the `.sxcu` given with `--uploader` joins an empty uploaders
//!   document in memory;
//! - personal: the desktop's `ApplicationConfig`, `UploadersConfig` and `HotkeysConfig` are read through a read-only view
//!   of the files, and the secrets of the destinations come from the environment (`secrets.rs`).
//!
//! The windows a destination may open (a custom uploader's `{select}`, `{inputbox}` and `{outputbox}`, the email and the
//! YouTube window) are answered from the command line by [`Dialogs`] instead of being shown.
//!
//! Original: none. Ported from: `$TS` `apps/cli/src/services.ts` and `custom-uploader/answers.ts` (`createAnsweredPrompts`).

use crate::Env;
use crate::destinations::{Answer, EmailAnswers, Function, YouTubeAnswers};
use crate::secrets::EnvSecrets;
use crate::usage::CliError;
use std::io::{BufRead, IsTerminal, Write};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use sx_contracts::cancel::{CancelSource, CancelToken};
use sx_feature_settings::SettingsDeps;
use sx_feature_settings::store::{Kind, host_os, load};
use sx_feature_upload::custom::{CustomUploaderService, SxcuFile};
use sx_feature_upload::platform_mega::SystemEntropy;
use sx_feature_upload::prompts::{DialogHost, DialogSize};
use sx_feature_upload::{MemoryStore, UploadServices, UploadersStore};
use sx_platform::bundle::Platform;
use sx_platform::error::{PlatformError, PlatformResult};
use sx_platform::fs::{DirEntry, FileStat, FileSystem};
use sx_platform::launcher::Launcher;
use sx_platform::native::common::net::{
    NativeFtpClient, NativeFtpConfig, NativeHttpClient, NativeHttpConfig, NativeSftpClient, NativeSftpConfig,
    NativeSmtpClient, NativeSmtpConfig,
};
use sx_platform::native::shell::files::NativeFileSystem;
use sx_platform::native::shell::paths::NativePaths;
use sx_platform::net::HttpClient;
use sx_platform::time::SystemClock;
use sx_sharex_json::{Object, Value};

/// What the command line answers the windows with.
pub struct Options {
    /// The `--answer` flags.
    pub answers: Vec<Answer>,
    /// `--to` / `--subject`.
    pub email: EmailAnswers,
    /// `--title` / `--description` / `--privacy`, when one was given.
    pub youtube: Option<YouTubeAnswers>,
}

/// The pages the destinations asked to open (the share pages of the social sites): the command prints them instead.
#[derive(Default)]
pub struct Opened(Mutex<Vec<String>>);

impl Opened {
    /// The pages, in the order they were asked for.
    pub fn pages(&self) -> Vec<String> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

impl Launcher for Opened {
    fn open_url(&self, url: &str) -> PlatformResult<()> {
        // A page to open is the command's output (the share page of Facebook, Reddit…)
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(url.to_owned());
        Ok(())
    }

    fn open_path(&self, _path: &Path) -> PlatformResult<()> {
        Err(PlatformError::Unsupported("Opening a file on the command line"))
    }

    fn reveal(&self, _path: &Path) -> PlatformResult<()> {
        Err(PlatformError::Unsupported("Showing a file on the command line"))
    }
}

/// The real file system with every write turned into a no-op, so loading the desktop's settings can never change them.
struct ReadOnly(Arc<dyn FileSystem>);

impl FileSystem for ReadOnly {
    fn read(&self, path: &Path) -> PlatformResult<Vec<u8>> {
        self.0.read(path)
    }

    fn write_atomic(&self, _path: &Path, _bytes: &[u8], _keep_backup: bool) -> PlatformResult<()> {
        Ok(())
    }

    fn write_if_absent(&self, _path: &Path, _bytes: &[u8]) -> PlatformResult<bool> {
        Ok(false)
    }

    fn append(&self, _path: &Path, _bytes: &[u8]) -> PlatformResult<()> {
        Ok(())
    }

    fn copy(&self, _from: &Path, _to: &Path) -> PlatformResult<()> {
        Ok(())
    }

    fn list(&self, path: &Path) -> PlatformResult<Vec<DirEntry>> {
        self.0.list(path)
    }

    fn stat(&self, path: &Path) -> PlatformResult<FileStat> {
        self.0.stat(path)
    }

    fn rename(&self, _from: &Path, _to: &Path) -> PlatformResult<()> {
        Ok(())
    }

    fn delete(&self, _path: &Path) -> PlatformResult<()> {
        Ok(())
    }

    fn trash(&self, _path: &Path) -> PlatformResult<()> {
        // Moving a file to the Trash is a write too: it changes nothing here
        Ok(())
    }

    fn create_dir_all(&self, _path: &Path) -> PlatformResult<()> {
        Ok(())
    }

    fn free_space(&self, path: &Path) -> PlatformResult<u64> {
        self.0.free_space(path)
    }
}

/// What the prompts of one run have seen.
#[derive(Default)]
struct DialogState {
    /// How many `{select}` questions were asked.
    selects: u32,
    /// How many `{inputbox}` questions were asked.
    inputs: u32,
    /// The `{outputbox}` texts, in order.
    outputs: Vec<(String, String)>,
    /// Why the run was stopped: the first question that could not be answered.
    failure: Option<String>,
}

/// The windows of the uploaders, answered from the command line: `--answer` for `{select}` and `{inputbox}`, else a
/// terminal question, else the run stops at once (FS-09-09: a prompt with no answer fails the upload instead of waiting for
/// a window that will never open). `{outputbox}` text is kept for the command to print.
pub struct Dialogs {
    answers: Vec<Answer>,
    email: EmailAnswers,
    youtube: Option<YouTubeAnswers>,
    /// Set when a question cannot be answered: the request in flight (or the next one) ends before any byte is sent.
    cancel: CancelToken,
    state: Mutex<DialogState>,
}

/// The text member `key` of a payload, empty when absent.
fn text_of(payload: &Value, key: &str) -> String {
    payload
        .as_object()
        .and_then(|object| object.get(key))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// An object value of text members.
fn object(pairs: &[(&str, String)]) -> Value {
    let mut members = Object::new();
    // Each pair in order
    for (key, text) in pairs {
        members.insert(*key, Value::String(text.clone()));
    }
    Value::Object(members)
}

/// One question on the terminal; `None` when standard input is no terminal (a pipe or a CI job fails fast instead) or was closed.
fn ask_terminal(question: &str) -> Option<String> {
    let stdin = std::io::stdin();
    // Only a terminal can answer
    if !stdin.is_terminal() {
        return None;
    }
    // The question goes to standard error so standard output stays the result
    let mut stderr = std::io::stderr();
    let _ = write!(stderr, "{question}");
    let _ = stderr.flush();
    let mut line = String::new();
    // Ctrl+D (end of input) closes the question without an answer
    match stdin.lock().read_line(&mut line) {
        Ok(0) | Err(_) => None,
        Ok(_) => Some(line.trim_end_matches(['\r', '\n']).to_owned()),
    }
}

impl Dialogs {
    /// The windows answered with `options`; `cancel` is set when a question has no answer.
    fn new(options: Options, cancel: CancelToken) -> Self {
        Self {
            answers: options.answers,
            email: options.email,
            youtube: options.youtube,
            cancel,
            state: Mutex::new(DialogState::default()),
        }
    }

    /// Why the run was stopped, when a question could not be answered.
    pub fn failure(&self) -> Option<String> {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .failure
            .clone()
    }

    /// The `{outputbox}` texts of the run: title and text, in order.
    pub fn outputs(&self) -> Vec<(String, String)> {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .outputs
            .clone()
    }

    /// Stops the run: the first reason is kept, and the requests end before anything is sent.
    fn fail(&self, message: String) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        // The first reason is the one worth reading
        if state.failure.is_none() {
            state.failure = Some(message);
        }
        self.cancel.cancel();
    }

    /// The next occurrence number (1-based) of a function.
    fn next_occurrence(&self, function: Function) -> u32 {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        // Each function counts its own occurrences
        let counter = match function {
            Function::Select => &mut state.selects,
            Function::InputBox => &mut state.inputs,
        };
        *counter += 1;
        *counter
    }

    /// 1. The flag answer of this occurrence, 2. else the terminal, 3. else the run stops here.
    fn answer(&self, function: Function, occurrence: u32, question: &str) -> Option<String> {
        let given = self
            .answers
            .iter()
            .find(|answer| answer.function == function && answer.occurrence == occurrence);
        // A flag answers this occurrence
        if let Some(answer) = given {
            return Some(answer.value.clone());
        }
        // Neither a flag nor a terminal answer: the upload stops here
        let typed = ask_terminal(question);
        // No terminal either: the run stops with the reason
        if typed.is_none() {
            self.fail(format!(
                "custom uploader needs an answer for {{{}}} #{occurrence} (use --answer)",
                function.name()
            ));
        }
        typed
    }

    /// `{select:a|b}`: the answer must be one of the offered values, or a 1-based position.
    fn select(&self, payload: &Value) -> Option<String> {
        let values: Vec<String> = payload
            .as_object()
            .and_then(|members| members.get("options"))
            .and_then(Value::as_array)
            .unwrap_or_default()
            .iter()
            .filter_map(|value| value.as_str().map(str::to_owned))
            .collect();
        let occurrence = self.next_occurrence(Function::Select);
        // The terminal question lists the numbered choices
        let choices: Vec<String> = values
            .iter()
            .enumerate()
            .map(|(index, value)| format!("{}) {value}", index + 1))
            .collect();
        let question = format!("{{select}} #{occurrence}: {}\n> ", choices.join("  "));
        let value = self.answer(Function::Select, occurrence, &question)?;
        // A value the uploader offers is the answer
        if values.contains(&value) {
            return Some(value);
        }
        // A number picks one by position (1-based)
        let by_position = value
            .parse::<usize>()
            .ok()
            .filter(|_| value.chars().all(|c| c.is_ascii_digit()))
            .and_then(|number| number.checked_sub(1))
            .and_then(|index| values.get(index));
        // Neither a value nor a valid position stops the run
        if by_position.is_none() {
            self.fail(format!(
                "\"{value}\" is not a choice of {{select}} #{occurrence} ({})",
                values.join(", ")
            ));
        }
        by_position.cloned()
    }

    /// `{inputbox:title|text}`: any answer is accepted.
    fn input_box(&self, payload: &Value) -> Option<String> {
        let occurrence = self.next_occurrence(Function::InputBox);
        let title = text_of(payload, "title");
        let initial = text_of(payload, "initial");
        // The terminal question shows the title and the default
        let default = if initial.is_empty() {
            String::new()
        } else {
            format!(" [{initial}]")
        };
        let question = format!("{{inputbox}} #{occurrence} {title}{default}: ");
        self.answer(Function::InputBox, occurrence, &question)
    }

    /// `{outputbox:title|text}`: the text is kept for the command to print.
    fn output_box(&self, payload: &Value) {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .outputs
            .push((text_of(payload, "title"), text_of(payload, "text")));
    }

    /// The email window: `--to` (else the remembered recipient) and `--subject` (else the default).
    fn email(&self, payload: &Value) -> Option<Value> {
        let to = self.email.to.clone().unwrap_or_else(|| text_of(payload, "to"));
        // No recipient anywhere: fail fast instead of sending to nobody
        if to.trim().is_empty() {
            self.fail("Email needs --to <address> on the command line".to_owned());
            return None;
        }
        let subject = self
            .email
            .subject
            .clone()
            .unwrap_or_else(|| text_of(payload, "subject"));
        Some(object(&[
            ("to", to),
            ("subject", subject),
            ("body", text_of(payload, "body")),
        ]))
    }

    /// The YouTube options window: a flag left out keeps the window's default.
    fn youtube(&self, payload: &Value) -> Value {
        // No YouTube flag: the window answers with what it was given
        let Some(answers) = &self.youtube else {
            return payload.clone();
        };
        object(&[
            (
                "title",
                answers.title.clone().unwrap_or_else(|| text_of(payload, "title")),
            ),
            (
                "description",
                answers
                    .description
                    .clone()
                    .unwrap_or_else(|| text_of(payload, "description")),
            ),
            (
                "visibility",
                answers
                    .privacy
                    .map_or_else(|| text_of(payload, "visibility"), str::to_owned),
            ),
        ])
    }
}

impl DialogHost for Dialogs {
    fn ask(&self, kind: &str, payload: Value, _size: DialogSize) -> Option<Value> {
        // One arm per window a destination can open
        match kind {
            "parser-select" => self.select(&payload).map(Value::String),
            "input-box" => self.input_box(&payload).map(Value::String),
            // The output box has nothing to answer
            "output-box" => {
                self.output_box(&payload);
                Some(Value::Null)
            }
            "email-upload" => self.email(&payload),
            "youtube-options" => Some(self.youtube(&payload)),
            // Questions of the server trust and the message boxes have no answer here: the server stays untrusted
            _ => None,
        }
    }
}

/// The engine of one command run and everything its report needs.
pub struct Services {
    /// The destinations, over the platform's HTTP, FTP, SFTP and SMTP clients.
    pub engine: Arc<UploadServices>,
    /// The uploaders document of the run (in memory: nothing is ever saved).
    pub store: Arc<MemoryStore>,
    /// The answers of the windows, and what they saw.
    pub dialogs: Arc<Dialogs>,
    /// The pages the destinations asked to open.
    pub opened: Arc<Opened>,
    /// The HTTP client (the URL upload downloads with it).
    pub http: Arc<dyn HttpClient>,
    /// Set when a question has no answer.
    pub cancel: CancelToken,
    /// The application document the default task settings come from (the schema defaults in a sandbox).
    pub application: Value,
    /// How to read the hotkeys document: only the desktop's settings have one.
    deps: Option<SettingsDeps>,
}

/// A settings file loaded, or the failure as a message.
fn load_document(deps: &SettingsDeps, kind: Kind, application: &Value) -> Result<Value, CliError> {
    load(deps, kind, application)
        .map(|loaded| loaded.value)
        .map_err(|error| CliError::failed(format!("The settings could not be read: {error}")))
}

impl Services {
    /// The services over the desktop's settings, read only, with the secrets of the environment.
    pub fn personal(env: Env, options: Options) -> Result<Self, CliError> {
        // 1. Files and folders; the policies of the bundle answer nothing on the command line
        let paths = Arc::new(NativePaths::detect());
        let platform = Platform::unsupported(Arc::new(NativeFileSystem), paths.clone());
        // 2. The secrets come from the environment only (a broken value fails here, without being printed)
        let secrets = EnvSecrets::from_env(env, platform.fs.as_ref()).map_err(CliError::failed)?;
        // 3. The settings files through a read-only view: loading can never change them
        let personal = crate::personal_folder(env, paths.as_ref());
        let deps = SettingsDeps {
            fs: Arc::new(ReadOnly(Arc::clone(&platform.fs))),
            secrets: Arc::new(secrets),
            policy: Arc::clone(&platform.policy),
            clock: Arc::new(SystemClock),
            personal: Some(personal.to_string_lossy().into_owned()),
            os: host_os(),
            application_version: crate::VERSION.to_owned(),
            machine_name: env("HOSTNAME")
                .or_else(|| env("COMPUTERNAME"))
                .unwrap_or_default(),
            is_64_bit: cfg!(target_pointer_width = "64"),
            cipher: None,
            legacy_decryptor: None,
            install_candidates: Vec::new(),
            personal_config: None,
        };
        // 4. The application settings first: the uploaders file may be machine specific
        let application = load_document(&deps, Kind::Application, &Value::Null)?;
        let uploaders = load_document(&deps, Kind::Uploaders, &application)?;
        Self::assemble(uploaders, application, options, Some(deps))
    }

    /// The services over empty settings; the `.sxcu` text joins the uploaders list in memory (never saved).
    pub fn sandbox(options: Options, uploader: &str) -> Result<Self, CliError> {
        let settings = |error: sx_config::ConfigError| CliError::failed(error.to_string());
        let document = sx_config::default_value("UploadersConfig").map_err(settings)?;
        let application = sx_config::application::create().map_err(settings)?;
        let services = Self::assemble(document, application, options, None)?;
        // The item is checked and added exactly like an import of the custom uploader window
        let custom = CustomUploaderService::new(
            services.store.clone(),
            services.engine.clone(),
            Arc::new(SystemEntropy),
            crate::VERSION,
        );
        let report = custom.import_files(&[SxcuFile {
            name: "uploader.sxcu".to_owned(),
            text: uploader.to_owned(),
        }]);
        // A refused file stops the command with the reason
        if let Some(reason) = report.errors.first() {
            return Err(CliError::failed(reason.clone()));
        }
        Ok(services)
    }

    /// The pieces every run has: the platform's network clients and the engine over them.
    fn assemble(
        document: Value,
        application: Value,
        options: Options,
        deps: Option<SettingsDeps>,
    ) -> Result<Self, CliError> {
        // 1. The network clients of the platform (the command line sends as "ShareX")
        let http: Arc<dyn HttpClient> = Arc::new(
            NativeHttpClient::new(NativeHttpConfig {
                user_agent: "ShareX".to_owned(),
                ..NativeHttpConfig::default()
            })
            .map_err(|error| CliError::failed(error.to_string()))?,
        );
        // 2. The prompts and the browser stand-in that records the pages
        let cancel = CancelToken::default();
        let dialogs = Arc::new(Dialogs::new(options, cancel.clone()));
        let opened = Arc::new(Opened::default());
        let store = Arc::new(MemoryStore::new(document));
        // 3. The engine with every destination kind (HTTP, FTP / SFTP, SMTP, the browser, local files)
        let engine = Arc::new(
            UploadServices::new(Arc::clone(&http), store.clone(), Arc::new(SystemClock))
                .with_remote(
                    Arc::new(NativeFtpClient::new(NativeFtpConfig::default())),
                    Arc::new(NativeSftpClient::new(NativeSftpConfig::default())),
                )
                .with_mail(Arc::new(NativeSmtpClient::new(NativeSmtpConfig::default())))
                .with_browser(opened.clone())
                .with_files(Arc::new(NativeFileSystem)),
        );
        engine.set_dialogs(dialogs.clone());
        Ok(Self {
            engine,
            store,
            dialogs,
            opened,
            http,
            cancel,
            application,
            deps,
        })
    }

    /// The desktop's workflows (`HotkeysConfig`); a sandbox has none.
    pub fn hotkeys(&self) -> Result<Value, CliError> {
        // Only the desktop's settings have a hotkeys file
        match &self.deps {
            Some(deps) => load_document(deps, Kind::Hotkeys, &self.application),
            None => Ok(Value::Null),
        }
    }

    /// Changes one switch of the uploaders document in memory only: a flag of the command line overrides the saved setting.
    pub fn set_uploader_switch(&self, key: &str, value: bool) {
        let mut document = self.store.get();
        // Only an object document has members
        if let Some(members) = document.as_object_mut() {
            members.insert(key, Value::Bool(value));
        }
        self.store.replace(document);
    }
}
