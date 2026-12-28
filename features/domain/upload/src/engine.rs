//! The real upload engine: runs a registered destination over the platform HTTP client with the uploaders settings of the
//! document, and maps the result for the task pipeline and the custom uploader test.
//!
//! Original: `UploaderFactory` + `GenericUploader.Upload` as called by `WorkerTask.DoUpload`. Ported from: `$TS` `upload-service.ts`
//! (`runUpload`). The windows a destination may ask for (email, YouTube options, trust prompt, a custom uploader's select and
//! input boxes) go through the [`DialogHost`] the desktop sets with [`UploadServices::set_dialogs`]; without one they answer
//! "unavailable", which the destinations treat as "no window on this host".

use crate::choices::{CustomUploaders, DataKind, DestinationChoice, Overrides, destination_choices};
use crate::config::UploadersStore;
use crate::custom::{EngineResult, UploadEngine, UploadRequest as CustomRequest};
use crate::custom_destinations;
use crate::doc::{read_oauth1, read_oauth2};
use crate::pages::page_of_uploader;
use crate::platform_mega::{SystemEntropy, unit_float};
use crate::prompts::{DialogHost, UploaderPrompts};
use crate::remote::PlatformRemote;
use crate::transport::{PlatformTransport, StoppableTransport};
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use sx_contracts::cancel::Cancel;
use sx_http_codec::registrations::{CLIENT_REGISTRATIONS, registration_for};
use sx_platform::fs::FileSystem;
use sx_platform::launcher::Launcher;
use sx_platform::net::{
    FtpClient, HttpClient, MailAttachment, MailMessage, SftpClient, SmtpAccount, SmtpClient, SmtpSecurity,
};
use sx_platform::time::Clock;
use sx_sharex_json::{Value, WriteOptions, write_json};
use sx_uploaders::destinations::api_keys::ApiKeys;
use sx_uploaders::destinations::ports::{
    LocalFiles, Mail, Mailer, PortError, Ports, Prompts, RemoteConnector, SmtpServer,
};
use sx_uploaders::destinations::{Action, Entry, Env, entries};
use sx_uploaders::registry::uploader_meta;
use sx_uploaders::request::Requester;
use sx_uploaders::types::{ConfigSource, MapConfig, UploadResult};

/// What one run of a destination gave back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    /// The link of the upload (the shortened one for shorteners).
    pub url: Option<String>,
    /// The thumbnail link.
    pub thumbnail_url: Option<String>,
    /// The deletion link.
    pub deletion_url: Option<String>,
    /// The raw response text.
    pub response: Option<String>,
    /// The HTTP status of the last response (`ResponseInfo.StatusCode`).
    pub response_status: Option<u16>,
    /// The URL the last response came from (`ResponseInfo.ResponseURL`).
    pub response_url: Option<String>,
    /// The headers of the last response in order.
    pub response_headers: Vec<(String, String)>,
    /// The error texts; an outcome without any worked.
    pub errors: Vec<String>,
    /// Whether the destination promises a link (`IsURLExpected`); the pipeline forgives errors beside a link only when it does.
    pub url_expected: bool,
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
    /// SMTP for the email destination, when the platform has it.
    mail: Option<PlatformMailer>,
    /// The browser the sharing services open their pages in, when the platform has a launcher.
    launcher: Option<Arc<dyn Launcher>>,
    /// The local files the shared folder writes to, when the platform has a file system.
    files: Option<PlatformFiles>,
    /// The windows a destination may ask for; set once by the host that has windows (the engine is built before they exist).
    dialogs: OnceLock<Arc<dyn DialogHost + Send + Sync>>,
}

/// Whether an upload to a destination can work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setup {
    /// It has all it needs.
    Ready,
    /// The user has not set it up.
    Missing,
    /// It needs an application key this build does not have.
    NoAppKey,
}

/// The client id the account `member` signs in with: the user's own, else the registration of the build.
fn client_id_of(document: &Value, member: &str) -> String {
    let (two, one) = (read_oauth2(document, member), read_oauth1(document, member));
    // An account is of one of the two kinds, and the other reads as blank
    let own = if two.client_id.is_empty() {
        one.consumer_key
    } else {
        two.client_id
    };
    registration_for(member, Some(&own), None).client_id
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
            mail: None,
            launcher: None,
            files: None,
            dialogs: OnceLock::new(),
        }
    }

    /// Lets destinations ask the user: their email, YouTube, server trust, `{select:}` and `{inputbox:}` questions are shown by
    /// `host`, and the upload that asked waits for the answer. Only the first host counts (the engine has one UI).
    pub fn set_dialogs(&self, host: Arc<dyn DialogHost + Send + Sync>) {
        // A second host is ignored: the first one is the app's window host and stays
        let _ = self.dialogs.set(host);
    }

    /// The same engine with FTP, FTPS and SFTP uploads over `ftp` and `sftp`.
    pub fn with_remote(mut self, ftp: Arc<dyn FtpClient>, sftp: Arc<dyn SftpClient>) -> Self {
        self.remote = Some(PlatformRemote::new(ftp, sftp));
        self
    }

    /// The same engine with the email destination sending over `smtp` (C4: without it a sent mail failed after its window).
    pub fn with_mail(mut self, smtp: Arc<dyn SmtpClient>) -> Self {
        self.mail = Some(PlatformMailer(smtp));
        self
    }

    /// The same engine with the sharing services opening their pages through `launcher` (`$TS` `upload-service.ts`:
    /// `openUrl: (url) => deps.launcher.launch({ kind: "open-url", url })`).
    pub fn with_browser(mut self, launcher: Arc<dyn Launcher>) -> Self {
        self.launcher = Some(launcher);
        self
    }

    /// The same engine with the shared folder writing through `fs` (`$TS` `upload-service.ts`: `fileSystem: deps.fs`).
    pub fn with_files(mut self, fs: Arc<dyn FileSystem>) -> Self {
        self.files = Some(PlatformFiles(fs));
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

    /// Whether the destination `id` has what it needs under the settings of `document` (Original: `UploadersConfigValidator.Validate`;
    /// `$TS validateDestination`): the same check the upload runs, over the same flat settings map.
    pub fn is_configured(&self, id: &str, document: &Value) -> bool {
        self.ready(id, &config_of(document, &[]))
    }

    /// What the destination `id` still needs before an upload can work, under the settings of `document`.
    pub fn setup_of(&self, id: &str, document: &Value) -> Setup {
        // A service that cannot work in this build comes first: setting it up would lead nowhere
        if self.is_missing_app_key(id, document) {
            return Setup::NoAppKey;
        }
        // Paste.ee has no check of its own, but refuses an upload with neither the user's key nor the application's
        let has_key = id != "text:Paste_ee"
            || !self.keys.paste_ee_application_key.is_empty()
            || document
                .as_object()
                .and_then(|o| o.get("Paste_eeUserKey"))
                .and_then(Value::as_str)
                .is_some_and(|key| !key.is_empty());
        // Everything else is the check of an upload
        if has_key && self.is_configured(id, document) {
            Setup::Ready
        } else {
            Setup::Missing
        }
    }

    /// Whether the destination `id` needs an application key of ShareX that this build does not have, so that no upload and no
    /// sign-in can work whatever the user sets up. A client id of the user's own in the settings stands in for the key.
    fn is_missing_app_key(&self, id: &str, document: &Value) -> bool {
        // Services whose own protocol sends the key with every request
        let sent = match id {
            "text:Pastebin" => Some(&self.keys.pastebin_key),
            "file:SendSpace" => Some(&self.keys.send_space_key),
            "image:ImageShack" => Some(&self.keys.image_shack_key),
            "file:MediaFire" => Some(&self.keys.media_fire_api_key),
            // Imgur sends its client id, also for an anonymous upload
            "image:Imgur" => Some(&self.keys.imgur_client_id),
            _ => None,
        };
        // The account of the service's settings page, when it is one that signs in with a registered application
        let client = page_of_uploader(id)
            .into_iter()
            .flat_map(|page| page.members)
            .find(|member| CLIENT_REGISTRATIONS.iter().any(|(name, _)| name == *member))
            .map(|member| client_id_of(document, member));
        // Either of the two is enough; a service that needs neither has no key to miss
        (sent.is_some() || client.is_some())
            && sent.is_none_or(String::is_empty)
            && client.is_none_or(|id| id.is_empty())
    }

    /// [`Self::is_configured`] over settings that were flattened already.
    fn ready(&self, id: &str, config: &Flat) -> bool {
        // Not a destination at all
        let Some(meta) = uploader_meta(id) else {
            return false;
        };
        // The redirects to the file destination need no settings of their own
        if meta.redirect {
            return true;
        }
        // A destination without an implementation is not ready
        self.entry(id)
            .is_some_and(|entry| (entry.check)(config, &self.keys))
    }

    /// The destinations the before-upload window lists for this kind of data: the ones whose settings are complete, with their
    /// names (`custom_index`: the custom uploader a task overrides with).
    pub fn choices(&self, data: DataKind, custom_index: Option<i64>) -> Vec<DestinationChoice> {
        let document = self.store.get();
        let config = config_of(&document, &[]);
        let over = custom_index.map(|custom_index| Overrides {
            custom: true,
            custom_index,
            ..Overrides::default()
        });
        destination_choices(
            &|id| self.ready(id, &config),
            &CustomUploaders::from_doc(&document),
            data,
            over.as_ref(),
        )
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
        // No one waits for the early link
        self.upload_early(id, file_name, bytes, custom_index, cancel, None)
    }

    /// [`Self::upload`] that tells `early` the link as soon as the destination knows it (S3, Azure, Google Cloud and FTP
    /// know it before their request ends: `EarlyCopyURL`).
    pub fn upload_early(
        &self,
        id: &str,
        file_name: &str,
        bytes: &[u8],
        custom_index: Option<i64>,
        cancel: &dyn Cancel,
        early: Option<&dyn Fn(&str)>,
    ) -> Result<Outcome, Refused> {
        // No FTP override: the account selected in the settings is used
        self.upload_overriding(id, file_name, bytes, (custom_index, None), cancel, early)
    }

    /// [`Self::upload_early`] for a task that overrides the custom uploader (`OverrideCustomUploader`, `CustomUploaderIndex`)
    /// and/or the FTP account (`OverrideFTP`, `FTPIndex`); `overrides` is `(custom uploader index, FTP account index)`.
    pub fn upload_overriding(
        &self,
        id: &str,
        file_name: &str,
        bytes: &[u8],
        overrides: (Option<i64>, Option<i64>),
        cancel: &dyn Cancel,
        early: Option<&dyn Fn(&str)>,
    ) -> Result<Outcome, Refused> {
        let (custom_index, ftp_index) = overrides;
        // The settings this run reads on top of the document
        let mut extra: Vec<(&str, String)> = custom_index
            .map(|i| ("CustomUploaderIndex", i.to_string()))
            .into_iter()
            .collect();
        // Original: `FTPFileUploaderService`: `OverrideFTP` takes the account `FTPIndex` instead of the selected one; the FTP
        // destination reads `FTPIndex` and clamps it into the list
        if let Some(index) = ftp_index {
            extra.push(("FTPIndex", index.to_string()));
        }
        // A file destination takes the bytes, a link destination cannot
        self.run(id, &extra, cancel, early, |entry, env| match entry.action {
            Action::File(run) => Some(run(env, file_name, bytes)),
            // A link destination cannot take a file
            Action::Url(_) => None,
        })
    }

    /// Runs a link destination (shortener or sharing service) on `url`; a set `cancel` ends the request in flight.
    pub fn link(&self, id: &str, url: &str, cancel: &dyn Cancel) -> Result<Outcome, Refused> {
        self.run(id, &[], cancel, None, |entry, env| match entry.action {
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
        early: Option<&dyn Fn(&str)>,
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
        match self.with_env_early(extra, Some(cancel), early, |env| call(entry, env)) {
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
        // These runs have no one waiting for an early link
        self.with_env_early(extra, cancel, None, work)
    }

    /// [`Self::with_env_stoppable`] whose destinations tell `early` their link before the request ends.
    fn with_env_early<R>(
        &self,
        extra: &[(&str, String)],
        cancel: Option<&dyn Cancel>,
        early: Option<&dyn Fn(&str)>,
        work: impl FnOnce(&Env<'_>) -> R,
    ) -> R {
        // The env borrows every piece, so it lives only for the closure
        let document = self.store.get();
        let config = config_of(&document, extra);
        let now = self.clock.now_ms();
        let seed = Mutex::new(now | 1);
        // A xorshift stream is enough for the multipart boundaries; keys and nonces come from `unit` below
        let random = || {
            let mut state = seed.lock().unwrap_or_else(PoisonError::into_inner);
            *state ^= *state << 13;
            *state ^= *state >> 7;
            *state ^= *state << 17;
            (*state >> 11) as f64 / (1u64 << 53) as f64
        };
        // The user's windows, when the host has them: a destination that asks waits inside `ask` on this thread only
        let prompts = self.dialogs.get().map(|host| UploaderPrompts::new(host.as_ref()));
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
        // Destinations make keys, salts and nonces of this (PrivateBin, MEGA, OAuth), so it is the system's secure generator
        let unit = || unit_float(&SystemEntropy);
        // The sharing services open their page through the launcher; a launcher that refuses is an error of the run, as the
        // rejected `openUrl` promise is one in `$TS`
        let open = self.launcher.as_ref().map(|launcher| {
            let requester = &requester;
            move |url: &str| {
                // The platform's error names what was wrong and never echoes the address (user content, convention §13)
                if let Err(error) = launcher.open_url(url) {
                    requester.add_error(&error.to_string());
                }
            }
        });
        let env = Env {
            requester: &requester,
            config: &config,
            keys: &self.keys,
            now_ms: now,
            random: &unit,
            sleep: &sleep,
            save: &save,
            on_early_url: early,
            on_progress: None,
            ports: Ports {
                open_url: open.as_ref().map(|f| f as &dyn Fn(&str)),
                remote: self.remote.as_ref().map(|r| r as &dyn RemoteConnector),
                mail: self.mail.as_ref().map(|m| m as &dyn Mailer),
                files: self.files.as_ref().map(|f| f as &dyn LocalFiles),
                prompts: prompts.as_ref().map(|p| p as &dyn Prompts),
            },
        };
        let result = work(&env);
        // What the run asked to keep (a refreshed token, a pinned fingerprint) goes into the document before anyone looks at it again
        self.write_saved();
        result
    }

    /// Writes the settings the last runs asked to save into the document and asks for the save (FS-10-03, FS-10-07: a token
    /// refreshed before or during an upload must outlive the upload).
    fn write_saved(&self) {
        // Take the queue so a setting is written once, and release the lock before the document is touched
        let saved = std::mem::take(&mut *self.saved.lock().unwrap_or_else(PoisonError::into_inner));
        // A run that saved nothing leaves the document and the save alone
        if saved.is_empty() {
            return;
        }
        let mut document = self.store.get();
        // Each setting in the order the destination saved it
        for (key, value) in &saved {
            crate::doc::apply_saved(&mut document, key, value);
        }
        self.store.replace(document);
        self.store.save_soon();
    }
}

/// Sends the email destination's messages over the platform's SMTP client.
struct PlatformMailer(Arc<dyn SmtpClient>);

impl Mailer for PlatformMailer {
    fn send(&self, mail: &Mail, server: &SmtpServer) -> Result<(), PortError> {
        // The file goes along as the one attachment
        let message = MailMessage {
            from: mail.from.clone(),
            to: vec![mail.to.clone()],
            subject: mail.subject.clone(),
            text: mail.text.clone(),
            attachments: mail
                .attachment
                .iter()
                .map(|(file_name, data)| MailAttachment {
                    file_name: file_name.clone(),
                    data: data.clone(),
                })
                .collect(),
        };
        // `tls` is implicit TLS (port 465), `starttls` upgrades; the server needs a login only when a user is set
        let secure = match server.secure.as_str() {
            "tls" => SmtpSecurity::Tls,
            "starttls" => SmtpSecurity::StartTls,
            _ => SmtpSecurity::None,
        };
        let account = SmtpAccount {
            host: server.host.clone(),
            port: server.port,
            username: Some(server.username.clone()).filter(|u| !u.is_empty()),
            password: Some(server.password.clone()).filter(|p| !p.is_empty()),
            secure,
        };
        // The mail port has no stop of its own: the send ends with the SMTP client's timeout
        self.0
            .send(&message, &account, &NeverStopped)
            .map_err(|e| PortError::new(&e.to_string()))
    }
}

/// Writes the shared folder's files on the platform's file system.
struct PlatformFiles(Arc<dyn FileSystem>);

impl LocalFiles for PlatformFiles {
    fn write_file(&self, path: &str, data: &[u8]) -> Result<(), PortError> {
        // The file replaces one of the same name and the missing folders are created (`$TS` `fs.writeFile`); the write goes
        // through a temporary file, so a reader of the folder never sees half a file
        self.0
            .write_atomic(Path::new(path), data, false)
            .map_err(|e| PortError::new(&e.to_string()))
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
        // The status line, the address and the headers come from the last response, when the destination got one
        response_status: result.response_info.as_ref().map(|info| info.status_code),
        response_url: result
            .response_info
            .as_ref()
            .map(|info| info.response_url.clone()),
        response_headers: result
            .response_info
            .as_ref()
            .map(|info| info.headers.clone())
            .unwrap_or_default(),
        errors,
        url_expected: result.is_url_expected,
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
