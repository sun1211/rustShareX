//! The real upload engine: runs a registered destination over the platform HTTP client with the uploaders settings of the
//! document, and maps the result for the task pipeline and the custom uploader test.
//!
//! Original: `UploaderFactory` + `GenericUploader.Upload` as called by `WorkerTask.DoUpload`. Ported from: `$TS` `upload-service.ts`
//! (`runUpload`). The windows a destination may ask for (email, YouTube options, trust prompt) are not wired here: they answer
//! "unavailable", which the destinations treat as "no window on this host".

use crate::config::UploadersStore;
use crate::custom::{EngineResult, UploadEngine, UploadRequest as CustomRequest};
use crate::custom_destinations;
use crate::remote::PlatformRemote;
use crate::transport::{PlatformTransport, StoppableTransport};
use std::sync::{Arc, Mutex, PoisonError};
use sx_contracts::cancel::Cancel;
use sx_platform::net::{FtpClient, HttpClient, SftpClient};
use sx_platform::time::Clock;
use sx_sharex_json::{Value, WriteOptions, write_json};
use sx_uploaders::destinations::api_keys::ApiKeys;
use sx_uploaders::destinations::ports::{Ports, RemoteConnector};
use sx_uploaders::destinations::{Action, Entry, Env, entries};
use sx_uploaders::request::Requester;
use sx_uploaders::types::{ConfigSource, MapConfig, UploadResult};

/// What one run of a destination gave back.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    /// The link of the upload (the shortened one for shorteners).
    pub url: Option<String>,
    /// The thumbnail link.
    pub thumbnail_url: Option<String>,
    /// The deletion link.
    pub deletion_url: Option<String>,
    /// The raw response text.
    pub response: Option<String>,
    /// The error texts; an outcome without any worked.
    pub errors: Vec<String>,
}

/// Why a destination did not run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// No such destination, or its settings are not complete.
    NotConfigured,
    /// The upload was stopped.
    Cancelled,
}

/// The settings of the uploaders document as the flat text map the destinations read.
struct Flat(MapConfig);

impl ConfigSource for Flat {
    fn text(&self, key: &str) -> Option<&str> {
        self.0.text(key)
    }
}

/// Adds every scalar of `value` under its dotted path, and a list or object also as JSON text under its own path.
fn flatten(path: &str, value: &Value, out: &mut Vec<(String, String)>) {
    // One arm per kind of value
    match value {
        // A scalar is its text
        Value::String(text) => out.push((path.to_owned(), text.clone())),
        Value::Bool(flag) => out.push((path.to_owned(), flag.to_string())),
        Value::Number(number) => out.push((path.to_owned(), number.to_string())),
        // Nothing to read from null
        Value::Null => {}
        // A list is read whole (`CustomUploadersList`, `FTPAccountList`) and by item
        Value::Array(items) => {
            // The list as JSON text, when it can be written
            if let Ok(text) = write_json(value, WriteOptions::default()) {
                out.push((path.to_owned(), text));
            }
            // Each item under `path.index` for the destinations that read one account
            for (index, item) in items.iter().enumerate() {
                flatten(&format!("{path}.{index}"), item, out);
            }
        }
        // An object is read whole and member by member
        Value::Object(members) => {
            // The object as JSON text, when it can be written
            if let Ok(text) = write_json(value, WriteOptions::default()) {
                out.push((path.to_owned(), text));
            }
            // Members join with a dot
            for (name, member) in members.iter() {
                // A top-level member has no prefix, so the path does not start with a dot
                let child = if path.is_empty() {
                    name.to_owned()
                } else {
                    format!("{path}.{name}")
                };
                flatten(&child, member, out);
            }
        }
    }
}

/// The settings map of a document, with the per-task overrides on top.
fn config_of(document: &Value, extra: &[(&str, String)]) -> Flat {
    let mut pairs: Vec<(String, String)> = Vec::new();
    flatten("", document, &mut pairs);
    // A task override replaces the document's value of the same key
    pairs.retain(|(key, _)| !extra.iter().any(|(k, _)| k == key));
    pairs.extend(extra.iter().map(|(k, v)| ((*k).to_owned(), v.clone())));
    let refs: Vec<(&str, &str)> = pairs.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    Flat(MapConfig::from_pairs(&refs))
}

/// The engine: the destinations over one HTTP client and one document.
pub struct UploadServices {
    transport: PlatformTransport,
    store: Arc<dyn UploadersStore>,
    clock: Arc<dyn Clock>,
    keys: ApiKeys,
    /// A refreshed token the destination wants saved, waiting for the document to take it.
    saved: Mutex<Vec<(String, String)>>,
    /// FTP and SFTP connections, when the platform has them.
    remote: Option<PlatformRemote>,
}

impl UploadServices {
    /// An engine sending through `http`, reading settings from `store`.
    pub fn new(http: Arc<dyn HttpClient>, store: Arc<dyn UploadersStore>, clock: Arc<dyn Clock>) -> Self {
        Self {
            transport: PlatformTransport::new(http),
            store,
            clock,
            keys: ApiKeys::default(),
            saved: Mutex::new(Vec::new()),
            remote: None,
        }
    }

    /// The same engine with FTP, FTPS and SFTP uploads over `ftp` and `sftp`.
    pub fn with_remote(mut self, ftp: Arc<dyn FtpClient>, sftp: Arc<dyn SftpClient>) -> Self {
        self.remote = Some(PlatformRemote::new(ftp, sftp));
        self
    }

    /// The same engine with the application's API registrations.
    pub fn with_keys(mut self, keys: ApiKeys) -> Self {
        self.keys = keys;
        self
    }

    /// The registry row of a destination id, built-in or custom.
    fn entry(&self, id: &str) -> Option<&'static Entry> {
        entries()
            .into_iter()
            .chain(custom_destinations::ENTRIES.iter())
            .find(|e| e.id == id)
    }

    /// Whether the destination exists.
    pub fn is_known(&self, id: &str) -> bool {
        self.entry(id).is_some()
    }

    /// The ids of the destinations that take this data type (`image`, `text`, `file`) and have complete settings.
    pub fn offered(&self, data_type: &str) -> Vec<String> {
        let config = config_of(&self.store.get(), &[]);
        // Images and text also go to the file hosts
        let kinds: &[&str] = match data_type {
            "image" => &["image:", "file:"],
            "text" => &["text:", "file:"],
            _ => &["file:"],
        };
        entries()
            .into_iter()
            .chain(custom_destinations::ENTRIES.iter())
            .filter(|e| kinds.iter().any(|k| e.id.starts_with(k)))
            .filter(|e| (e.check)(&config, &self.keys))
            .map(|e| e.id.to_owned())
            .collect()
    }

    /// Uploads one file to the destination; a set `cancel` (the task's stop) ends the request in flight at once.
    pub fn upload(
        &self,
        id: &str,
        file_name: &str,
        bytes: &[u8],
        custom_index: Option<i64>,
        cancel: &dyn Cancel,
    ) -> Result<Outcome, Refused> {
        let extra: Vec<(&str, String)> = custom_index
            .map(|i| ("CustomUploaderIndex", i.to_string()))
            .into_iter()
            .collect();
        self.run(id, &extra, cancel, |entry, env| match entry.action {
            Action::File(run) => Some(run(env, file_name, bytes)),
            // A link destination cannot take a file
            Action::Url(_) => None,
        })
    }

    /// Runs a link destination (shortener or sharing service) on `url`; a set `cancel` ends the request in flight.
    pub fn link(&self, id: &str, url: &str, cancel: &dyn Cancel) -> Result<Outcome, Refused> {
        self.run(id, &[], cancel, |entry, env| match entry.action {
            Action::Url(run) => Some(run(env, url)),
            // A file destination cannot take a link
            Action::File(_) => None,
        })
    }

    /// The shared part: the settings check, the env, the destination and the mapping.
    fn run(
        &self,
        id: &str,
        extra: &[(&str, String)],
        cancel: &dyn Cancel,
        call: impl FnOnce(&Entry, &Env<'_>) -> Option<sx_uploaders::destinations::Uploaded>,
    ) -> Result<Outcome, Refused> {
        // An unknown destination cannot upload
        let entry = self.entry(id).ok_or(Refused::NotConfigured)?;
        let document = self.store.get();
        let config = config_of(&document, extra);
        // Incomplete settings send the user to the destination settings
        if !(entry.check)(&config, &self.keys) {
            return Err(Refused::NotConfigured);
        }
        // The destination answers with a result, or with a stop; its requests watch the cancel token
        match self.with_env_stoppable(extra, Some(cancel), |env| call(entry, env)) {
            Some(Ok(result)) => Ok(outcome_of(&result)),
            Some(Err(_)) => Err(Refused::Cancelled),
            // A destination of the wrong shape is a setup mistake
            None => Err(Refused::NotConfigured),
        }
    }

    /// The FTP and SFTP connector, when the platform has one.
    pub fn remote(&self) -> Option<&PlatformRemote> {
        self.remote.as_ref()
    }

    /// Runs `work` with an env over the current settings (and `extra` on top), the platform HTTP client and the remote clients.
    pub fn with_env<R>(&self, extra: &[(&str, String)], work: impl FnOnce(&Env<'_>) -> R) -> R {
        // Nothing stops these requests from outside
        self.with_env_stoppable(extra, None, work)
    }

    /// [`Self::with_env`] whose requests end as `Cancelled` soon after `cancel` is set.
    pub fn with_env_stoppable<R>(
        &self,
        extra: &[(&str, String)],
        cancel: Option<&dyn Cancel>,
        work: impl FnOnce(&Env<'_>) -> R,
    ) -> R {
        // The env borrows every piece, so it lives only for the closure
        let document = self.store.get();
        let config = config_of(&document, extra);
        let now = self.clock.now_ms();
        let seed = Mutex::new(now | 1);
        // A xorshift stream is enough for boundaries and nonces; keys never come from it
        let random = || {
            let mut state = seed.lock().unwrap_or_else(PoisonError::into_inner);
            *state ^= *state << 13;
            *state ^= *state >> 7;
            *state ^= *state << 17;
            (*state >> 11) as f64 / (1u64 << 53) as f64
        };
        // With a token, every request of the run watches it; without one the plain transport is used
        let stoppable = cancel.map(|cancel| StoppableTransport {
            inner: &self.transport,
            cancel,
        });
        // The requester sends through the stoppable transport when there is a token, the plain one otherwise
        let transport: &dyn sx_uploaders::request::Transport = match &stoppable {
            Some(stoppable) => stoppable,
            None => &self.transport,
        };
        let requester = Requester::new(transport, random);
        let sleep = |ms: u64| std::thread::sleep(std::time::Duration::from_millis(ms));
        let save = |key: &str, value: &str| {
            self.saved
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push((key.to_owned(), value.to_owned()));
        };
        let unit = || 0.5_f64;
        let env = Env {
            requester: &requester,
            config: &config,
            keys: &self.keys,
            now_ms: now,
            random: &unit,
            sleep: &sleep,
            save: &save,
            on_early_url: None,
            on_progress: None,
            ports: Ports {
                remote: self.remote.as_ref().map(|r| r as &dyn RemoteConnector),
                ..Ports::default()
            },
        };
        work(&env)
    }
}

/// The pipeline's view of an upload result.
fn outcome_of(result: &UploadResult) -> Outcome {
    let errors: Vec<String> = result.errors.list().iter().map(|e| e.text.clone()).collect();
    // A shortener's link is the shortened one
    let url = result.shortened_url.clone().or_else(|| result.url.clone());
    Outcome {
        url: url.filter(|u| !u.is_empty()),
        thumbnail_url: result.thumbnail_url.clone().filter(|u| !u.is_empty()),
        deletion_url: result.deletion_url.clone().filter(|u| !u.is_empty()),
        response: result.response.clone(),
        errors,
    }
}

/// A token nobody sets: the runs that have no Stop (the custom uploader test).
struct NeverStopped;

impl Cancel for NeverStopped {
    fn is_cancelled(&self) -> bool {
        false
    }
}

impl UploadEngine for UploadServices {
    fn upload(&self, request: &CustomRequest<'_>) -> Result<EngineResult, String> {
        // The custom uploader test runs the custom destination of the data type with the item under test selected
        let id = match request.data_type {
            "image" => "image:CustomImageUploader",
            "text" => "text:CustomTextUploader",
            _ => "file:CustomFileUploader",
        };
        let index = request
            .settings
            .as_object()
            .and_then(|o| o.get("CustomUploaderIndex"))
            .and_then(Value::as_f64)
            .map(|n| n as i64);
        // The test dialog has no Stop of its own: nothing cancels this run
        self.upload(id, request.file_name, request.bytes, index, &NeverStopped)
            .map(engine_result)
            .map_err(refusal_text)
    }

    fn shorten(&self, url: &str, _settings: &Value) -> Result<EngineResult, String> {
        self.link("shortener:CustomURLShortener", url, &NeverStopped)
            .map(engine_result)
            .map_err(refusal_text)
    }

    fn share(&self, url: &str, _settings: &Value) -> Result<EngineResult, String> {
        self.link("sharing:CustomURLSharingService", url, &NeverStopped)
            .map(engine_result)
            .map_err(refusal_text)
    }
}

/// The custom uploader test's view of an outcome.
fn engine_result(outcome: Outcome) -> EngineResult {
    EngineResult {
        url: outcome.url.unwrap_or_default(),
        errors: outcome.errors,
        response_text: outcome.response.unwrap_or_default(),
    }
}

/// The text of a refusal for the test dialog.
fn refusal_text(refused: Refused) -> String {
    // One text per refusal
    match refused {
        Refused::NotConfigured => "The custom uploader is not configured.".to_owned(),
        Refused::Cancelled => "The upload was cancelled.".to_owned(),
    }
}
