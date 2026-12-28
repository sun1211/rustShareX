//! The task pipeline's upload port over the real upload engine (plan B-30): destinations run on the platform HTTP client with
//! the uploaders settings of the document, so a capture that uploads reaches its host instead of failing with "engine not available".
//!
//! Original: `WorkerTask.DoUpload`'s call into `UploaderFactory`. Ported from: `$TS` `upload-service.ts` (`runUpload`).
//!
//! The same file is the window host of the uploaders (plan C4): [`UploadDialogs`] is the [`DialogHost`] an upload thread asks, and
//! [`DialogPump`] is the UI thread's half that shows each question in the shell's dialog window and sends the answer back.
//! Ported from: `$TS` `apps/desktop/src/main/dialogs.ts` (`createDialogHost`) and `adapters/uploader-prompts.ts`.

use std::collections::VecDeque;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::thread::ThreadId;
use sx_contracts::cancel::Cancel;
use sx_feature_tasks::pipeline::upload::{
    Attempt, Choice, UploadError, UploadPort, UploadRequest, UploadSettings, UploadSettingsPatch,
};
use sx_feature_upload::choices::DataKind;
use sx_feature_upload::prompts::{DialogHost, DialogSize};
use sx_feature_upload::{Outcome, Refused, UploadServices};
use sx_platform::error::PlatformResult;
use sx_platform::native::common::net::{
    MockHostHttpClient, NativeHttpClient, NativeHttpConfig, mock_host_from_env,
};
use sx_platform::net::{HttpClient, HttpOptions, HttpRequest, HttpResponse};
use sx_sharex_json::{Object, Value};
use sx_shell::Shell;
use sx_shell::prompts::{
    EmailValues, InputBoxRequest, MessageBoxButtons, MessageBoxIcon, MessageBoxRequest, MessageBoxResult,
    OutputBoxRequest, ParserSelectRequest, PromptAnswer, PromptId, PromptKind, ServerTrustRequest, TrustKind,
    YoutubeValues,
};

/// The destinations whose settings an upload asked to open (R-18), until the next frame opens the window. An upload runs
/// on a task thread, which cannot open a window, so the id waits here and [`settings_hook`] sends it to the UI thread's
/// dispatcher.
#[derive(Clone, Default)]
pub struct SettingsRequests(Arc<Mutex<Vec<String>>>);

impl SettingsRequests {
    /// Queues the settings page of destination `id` (`kind:Name`).
    pub fn push(&self, id: &str) {
        // A poisoned queue only means another thread panicked; the ids inside are plain text
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(id.to_owned());
    }

    /// Takes every queued id, oldest first.
    pub fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// The port: every call goes to the engine.
pub struct DesktopUploads {
    engine: Arc<UploadServices>,
    http: Arc<dyn sx_platform::net::HttpClient>,
    settings: SettingsRequests,
}

impl DesktopUploads {
    /// A port over `engine`; `http` downloads the URLs of the URL upload; a destination that is not set up queues its id
    /// in `settings`.
    pub fn new(
        engine: Arc<UploadServices>,
        http: Arc<dyn sx_platform::net::HttpClient>,
        settings: SettingsRequests,
    ) -> Self {
        Self {
            engine,
            http,
            settings,
        }
    }
}

/// The destination settings page that configures destination `id`; `None` for an id with no page (the window then opens
/// on the page it shows, or the first one).
///
/// Original: `DestinationSettingsWindow.NavigateTo`. Ported from: `$TS` `pipeline.ts` (`destinationPageOf`).
pub fn settings_page_of(id: &str) -> Option<&'static str> {
    sx_feature_upload::pages::page_of_uploader(id).map(|page| page.id)
}

/// Every frame: opens the destination settings window on the page of the destination an upload could not use. Several
/// requests in one frame end on the last one, so one window shows the last service (R-18).
pub fn settings_hook(requests: SettingsRequests) -> crate::app::FrameHook {
    Box::new(move |dispatcher| {
        // Only the newest request decides where the window ends up
        let Some(id) = requests.take().pop() else {
            // Nothing was asked since the last frame
            return;
        };
        // An empty page keeps the window where it is (a new window starts on its first page)
        let page = settings_page_of(&id).unwrap_or_default();
        // A refused request (the log has the detail) only means the window does not open
        let _ = dispatcher.dispatch(
            sx_kernel::Request::new("upload.dest.open", sx_contracts::origin::Origin::Ui)
                .params(serde_json::json!({ "page": page })),
        );
    })
}

/// The HTTP client every feature sends through (it replaces `platform.http` before the features are built): the platform's own
/// client until the settings name a proxy, then a client that sends through that proxy. A change of the proxy settings reaches
/// the next request of every holder, as the original reads `ProxySettings` for each `WebClient`.
///
/// Original: `ProxyInfo` read by `WebClient`. Ported from: `$TS` `pipeline.ts` (`proxyFor`). The proxy URL can hold the
/// proxy password: it stays inside the client and is never logged or shown (convention §13).
pub struct ProxiedHttp {
    /// The client the platform built, used again when no proxy is set.
    direct: Arc<dyn HttpClient>,
    /// The client the next request goes through.
    current: RwLock<Arc<dyn HttpClient>>,
    /// The upload buffer in bytes (`BufferSizePower`), 0 while none is set: the next request sends its body in slices of it.
    buffer: std::sync::atomic::AtomicUsize,
}

impl ProxiedHttp {
    /// A client that sends through `direct` until a proxy is set.
    pub fn new(direct: Arc<dyn HttpClient>) -> Self {
        Self {
            current: RwLock::new(Arc::clone(&direct)),
            direct,
            buffer: std::sync::atomic::AtomicUsize::new(0),
        }
    }

    /// Sends the bodies of later requests in slices of `bytes` (the original's `Uploader.BufferSize`).
    pub fn set_buffer_size(&self, bytes: usize) {
        self.buffer.store(bytes, std::sync::atomic::Ordering::Relaxed);
    }

    /// Sends later requests through the proxy at `proxy_url` (`http://[user:password@]host:port`), or through the platform's
    /// client again with `None`. A URL the client library cannot read is an error and the client stays as it was; the text of
    /// the error never holds the URL.
    pub fn set_proxy(&self, proxy_url: Option<&str>) -> Result<(), String> {
        // The client the next request goes through: the platform's own or one that holds the proxy
        let next: Arc<dyn HttpClient> = match proxy_url {
            // No proxy: the platform's own client
            None => Arc::clone(&self.direct),
            // A proxy: the native client with the same defaults as the platform's, plus the proxy URL
            Some(url) => {
                let config = NativeHttpConfig {
                    proxy_url: Some(url.to_owned()),
                    ..NativeHttpConfig::default()
                };
                let client = NativeHttpClient::new(config)
                    .map_err(|_| "the proxy settings are not valid".to_owned())?;
                // An e2e build sends provider hosts to its mock host, as the platform's client does
                Arc::new(MockHostHttpClient::new(client, mock_host_from_env()))
            }
        };
        *self.current.write().unwrap_or_else(PoisonError::into_inner) = next;
        Ok(())
    }
}

impl HttpClient for ProxiedHttp {
    fn request(&self, request: &HttpRequest, options: &HttpOptions<'_>) -> PlatformResult<HttpResponse> {
        // The client is taken out of the lock first, so a long request never holds it and a proxy change never waits for it
        let client = Arc::clone(&self.current.read().unwrap_or_else(PoisonError::into_inner));
        // The caller's own slice size wins; else the setting's, when one is set
        let buffer = self.buffer.load(std::sync::atomic::Ordering::Relaxed);
        let sized = HttpOptions {
            on_upload_progress: options.on_upload_progress,
            on_download_progress: options.on_download_progress,
            cancel: options.cancel,
            chunk_size: options.chunk_size.or((buffer > 0).then_some(buffer)),
        };
        client.request(request, &sized)
    }
}

/// The pipeline's view of an engine outcome.
fn attempt_of(outcome: Outcome) -> Attempt {
    Attempt {
        url: outcome.url,
        thumbnail_url: outcome.thumbnail_url,
        deletion_url: outcome.deletion_url,
        response: outcome.response,
        response_status: outcome.response_status,
        response_url: outcome.response_url,
        response_headers: outcome.response_headers,
        errors: outcome.errors,
        url_expected: outcome.url_expected,
    }
}

/// The pipeline's view of a refusal.
fn error_of(refused: Refused) -> UploadError {
    // One error per refusal
    match refused {
        Refused::NotConfigured => UploadError::NotConfigured,
        Refused::Cancelled => UploadError::Cancelled,
    }
}

impl UploadPort for DesktopUploads {
    fn is_known(&self, id: &str) -> bool {
        self.engine.is_known(id)
    }

    fn upload(&self, request: &UploadRequest, cancel: &dyn Cancel) -> Result<Attempt, UploadError> {
        // The task's stop token goes down to the HTTP client, so Stop ends the request in flight
        self.engine
            .upload_overriding(
                &request.destination,
                &request.file_name,
                &request.data,
                (request.custom_uploader_index, request.ftp_index),
                cancel,
                None,
            )
            .map(attempt_of)
            .map_err(error_of)
    }

    fn upload_early(
        &self,
        request: &UploadRequest,
        cancel: &dyn Cancel,
        early: &dyn Fn(&str),
    ) -> Result<Attempt, UploadError> {
        // The destination tells its link through `early` as soon as it knows it, while the request is still running
        self.engine
            .upload_overriding(
                &request.destination,
                &request.file_name,
                &request.data,
                (request.custom_uploader_index, request.ftp_index),
                cancel,
                Some(early),
            )
            .map(attempt_of)
            .map_err(error_of)
    }

    fn shorten(&self, url: &str, destination: &str, cancel: &dyn Cancel) -> Result<Attempt, UploadError> {
        self.engine
            .link(&format!("shortener:{destination}"), url, cancel)
            .map(attempt_of)
            .map_err(error_of)
    }

    fn share(&self, url: &str, destination: &str, cancel: &dyn Cancel) -> Result<Attempt, UploadError> {
        self.engine
            .link(&format!("sharing:{destination}"), url, cancel)
            .map(attempt_of)
            .map_err(error_of)
    }

    fn offered(&self, data_type: &str) -> Vec<String> {
        self.engine.offered(data_type)
    }

    fn open_settings(&self, id: &str) {
        // The upload runs on a task thread: the UI thread's frame opens the window from this queue
        self.settings.push(id);
    }

    fn choices(&self, data_type: &str, custom_index: Option<i64>) -> Vec<Choice> {
        // The data type of the window decides which hosts fit
        let data = match data_type {
            "image" => DataKind::Image,
            "text" => DataKind::Text,
            _ => DataKind::File,
        };
        self.engine
            .choices(data, custom_index)
            .into_iter()
            .map(|c| Choice {
                id: c.id,
                host: c.label,
                custom_name: c.custom_name,
            })
            .collect()
    }

    fn download(&self, url: &str) -> Result<(String, Vec<u8>), String> {
        let request = sx_platform::net::HttpRequest {
            method: "GET".to_owned(),
            url: url.to_owned(),
            headers: Vec::new(),
            body: Vec::new().into(),
            timeout_ms: None,
            follow_redirects: true,
        };
        let response = self
            .http
            .request(&request, &sx_platform::net::HttpOptions::default())
            .map_err(|e| e.to_string())?;
        // A 4xx or 5xx answer is not the file
        if response.status >= 400 {
            return Err(format!("The download failed with status {}.", response.status));
        }
        // The file name is the last path segment of the final URL, without query or fragment
        let path = response.url.split(['?', '#']).next().unwrap_or_default();
        let name = path
            .rsplit('/')
            .next()
            .filter(|n| !n.is_empty())
            .unwrap_or("download")
            .to_owned();
        Ok((name, response.body))
    }
}

/// The upload settings before the settings documents choose: the original's default destinations, copy-URL after the upload.
pub fn default_upload_settings() -> UploadSettings {
    UploadSettingsPatch {
        image_destination: Some("Imgur".to_owned()),
        text_destination: Some("Pastebin".to_owned()),
        image_file_destination: Some("Dropbox".to_owned()),
        text_file_destination: Some("Dropbox".to_owned()),
        file_destination: Some("Dropbox".to_owned()),
        ..UploadSettingsPatch::default()
    }
    .apply(UploadSettings::default())
}

/// One question an upload thread asked and the UI thread has not shown yet.
struct Pending {
    // The dialog kind of the upload feature's table (`email-upload`, `parser-select`, ...)
    kind: String,
    // What the dialog shows (may hold a recipient, a file name, a fingerprint: never logged)
    payload: Value,
    // The window size the upload feature names for the kind
    size: DialogSize,
    // Where the answer goes; dropping it without an answer ends the wait with "no answer"
    reply: Sender<Option<Value>>,
}

/// The questions waiting for the UI thread, and whether the app is quitting.
struct Waiting {
    queue: VecDeque<Pending>,
    closed: bool,
}

/// The [`DialogHost`] of the uploaders. An upload thread that asks is parked inside [`DialogHost::ask`] until the user answered;
/// only that thread waits, the UI thread keeps drawing. Cancel, a closed window and the quit all answer `None`.
pub struct UploadDialogs {
    waiting: Mutex<Waiting>,
    // Wakes the UI thread: a frame runs and the pump picks the question up
    waker: Arc<dyn Fn() + Send + Sync>,
    // The thread that draws; it must never wait for an answer that only it can give
    ui_thread: ThreadId,
}

impl UploadDialogs {
    /// The host for questions that `waker` announces to the UI thread; call it on the UI thread.
    pub fn new(waker: Arc<dyn Fn() + Send + Sync>) -> Self {
        Self {
            waiting: Mutex::new(Waiting {
                queue: VecDeque::new(),
                closed: false,
            }),
            waker,
            ui_thread: std::thread::current().id(),
        }
    }

    /// The questions that arrived since the last call, oldest first.
    fn take_pending(&self) -> Vec<Pending> {
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.queue.drain(..).collect()
    }

    /// Ends every wait with no answer and refuses new questions (the app is quitting).
    fn close(&self) {
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.closed = true;
        // Dropping the senders wakes every upload thread that waits for one of these
        waiting.queue.clear();
    }
}

impl DialogHost for UploadDialogs {
    fn ask(&self, kind: &str, payload: Value, size: DialogSize) -> Option<Value> {
        // The UI thread would wait for an answer only it can show, so a question asked on it is cancelled
        if std::thread::current().id() == self.ui_thread {
            return None;
        }
        let (reply, answer) = mpsc::channel();
        {
            let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
            // After the quit nobody will answer
            if waiting.closed {
                return None;
            }
            waiting.queue.push_back(Pending {
                kind: kind.to_owned(),
                payload,
                size,
                reply,
            });
        }
        // The next frame shows the question
        (self.waker)();
        // Parks this upload thread only: the answer, or `None` once the sender is dropped (cancelled, quit)
        answer.recv().ok().flatten()
    }
}

/// A question that is on screen.
struct Shown {
    prompt: PromptId,
    reply: Sender<Option<Value>>,
}

/// The UI thread's half of [`UploadDialogs`]: it shows what the uploaders asked and hands the answers back.
pub struct DialogPump {
    dialogs: Arc<UploadDialogs>,
    shown: Vec<Shown>,
}

impl DialogPump {
    /// The pump for `dialogs`.
    pub fn new(dialogs: Arc<UploadDialogs>) -> Self {
        Self {
            dialogs,
            shown: Vec::new(),
        }
    }

    /// Shows the questions that arrived and answers the ones the user answered; run once per frame on the UI thread.
    pub fn pump(&mut self, shell: &mut Shell) {
        // 1. Each new question becomes a prompt of the shell's dialog window, in the order it was asked
        for pending in self.dialogs.take_pending() {
            // A kind or payload the shell cannot show is cancelled, so the upload does not wait for ever
            let Some(kind) = get_prompt(&pending.kind, &pending.payload) else {
                let _ = pending.reply.send(None);
                continue;
            };
            let prompt = shell.prompt_sized(kind, (pending.size.width, pending.size.height));
            self.shown.push(Shown {
                prompt,
                reply: pending.reply,
            });
        }
        // 2. Each answered prompt sends its answer to the thread that waits for it; the others stay
        let on_screen = std::mem::take(&mut self.shown);
        // Each question on screen is answered, or goes back to wait
        for shown in on_screen {
            // Not answered yet: the window is still open
            let Some(answer) = shell.take_answer(shown.prompt) else {
                self.shown.push(shown);
                continue;
            };
            // A thread that stopped waiting has no receiver left; there is nobody to tell
            let _ = shown.reply.send(get_reply(&answer));
        }
    }
}

impl Drop for DialogPump {
    fn drop(&mut self) {
        // The app is quitting: every upload that waits gets "no answer" (the prompts still on screen drop their senders with `shown`)
        self.dialogs.close();
    }
}

/// The text member `key` of a payload, `None` when it is missing or not text.
fn get_text(payload: &Value, key: &str) -> Option<String> {
    payload.as_object()?.get(key)?.as_str().map(str::to_owned)
}

/// The text member `key`, empty when absent.
fn get_text_or_empty(payload: &Value, key: &str) -> String {
    get_text(payload, key).unwrap_or_default()
}

/// The text member `key` unless it is empty (an empty title means the default one).
fn get_text_filled(payload: &Value, key: &str) -> Option<String> {
    get_text(payload, key).filter(|text| !text.is_empty())
}

/// The shell prompt of a dialog kind and its payload; `None` for a kind the shell has no window for.
fn get_prompt(kind: &str, payload: &Value) -> Option<PromptKind> {
    // One arm per dialog kind of the upload feature's table (`dialog_size`, plus the select)
    match kind {
        "parser-select" => Some(get_select_prompt(payload)),
        "input-box" => Some(get_input_prompt(payload)),
        "output-box" => Some(get_output_prompt(payload)),
        "message-box" => Some(get_message_prompt(payload)),
        "email-upload" => Some(get_email_prompt(payload)),
        "youtube-options" => Some(get_youtube_prompt(payload)),
        "server-trust" => Some(get_trust_prompt(payload)),
        _ => None,
    }
}

/// S-DEST-06: the `options` of `{select:a|b|c}`.
fn get_select_prompt(payload: &Value) -> PromptKind {
    let options = payload
        .as_object()
        .and_then(|o| o.get("options"))
        .and_then(Value::as_array)
        .unwrap_or_default()
        .iter()
        .filter_map(|option| option.as_str().map(str::to_owned))
        .collect();
    PromptKind::ParserSelect(ParserSelectRequest { options })
}

/// S-COM-02: `{inputbox:title|text}`.
fn get_input_prompt(payload: &Value) -> PromptKind {
    PromptKind::Input(InputBoxRequest {
        title: get_text_filled(payload, "title"),
        message: get_text_filled(payload, "message"),
        initial: get_text_or_empty(payload, "initial"),
        ok_label: None,
        cancel_label: None,
    })
}

/// S-COM-03: `{outputbox:title|text}`.
fn get_output_prompt(payload: &Value) -> PromptKind {
    PromptKind::Output(OutputBoxRequest {
        title: get_text_filled(payload, "title"),
        text: get_text_or_empty(payload, "text"),
    })
}

/// S-COM-01: a question with the buttons and the icon the uploader names (`YesNo`, `question`).
fn get_message_prompt(payload: &Value) -> PromptKind {
    PromptKind::Message(MessageBoxRequest {
        caption: get_text_filled(payload, "title"),
        message: get_text_or_empty(payload, "message"),
        buttons: get_buttons(&get_text_or_empty(payload, "buttons")),
        icon: get_icon(&get_text_or_empty(payload, "icon")),
        default_button: 0,
    })
}

/// S-DEST-03: the defaults of the email.
fn get_email_prompt(payload: &Value) -> PromptKind {
    PromptKind::Email(EmailValues {
        to: get_text_or_empty(payload, "to"),
        subject: get_text_or_empty(payload, "subject"),
        body: get_text_or_empty(payload, "body"),
    })
}

/// S-DEST-04: the defaults of the video.
fn get_youtube_prompt(payload: &Value) -> PromptKind {
    PromptKind::Youtube(YoutubeValues {
        title: get_text_or_empty(payload, "title"),
        description: get_text_or_empty(payload, "description"),
        // The upload's own default when the request names none
        visibility: get_text(payload, "visibility").unwrap_or_else(|| "Public".to_owned()),
    })
}

/// S-NEW-10: the server and its fingerprints; the certificate fields are shown when the request has them.
fn get_trust_prompt(payload: &Value) -> PromptKind {
    // A port is a whole number that fits 16 bits; anything else is not shown
    let port = match payload.as_object().and_then(|o| o.get("port")) {
        Some(Value::Number(n)) => n.as_u64().and_then(|n| u16::try_from(n).ok()),
        _ => None,
    };
    PromptKind::ServerTrust(ServerTrustRequest {
        kind: TrustKind::from_name(&get_text_or_empty(payload, "kind")),
        host: get_text_or_empty(payload, "host"),
        port,
        fingerprint: get_text_or_empty(payload, "fingerprint"),
        pinned: get_text(payload, "pinned"),
        subject: get_text(payload, "subject"),
        issuer: get_text(payload, "issuer"),
        valid_from: get_text(payload, "validFrom"),
        valid_to: get_text(payload, "validTo"),
    })
}

/// The button set named in a message box request (the original `MessageBoxButtons` members); anything else is a lone OK.
fn get_buttons(name: &str) -> MessageBoxButtons {
    // One arm per member of the set
    match name {
        "OKCancel" => MessageBoxButtons::OkCancel,
        "AbortRetryIgnore" => MessageBoxButtons::AbortRetryIgnore,
        "YesNoCancel" => MessageBoxButtons::YesNoCancel,
        "YesNo" => MessageBoxButtons::YesNo,
        "RetryCancel" => MessageBoxButtons::RetryCancel,
        "CancelTryContinue" => MessageBoxButtons::CancelTryContinue,
        _ => MessageBoxButtons::Ok,
    }
}

/// The icon named in a message box request; anything else is no icon.
fn get_icon(name: &str) -> MessageBoxIcon {
    // One arm per icon the uploaders use
    match name {
        "error" => MessageBoxIcon::Error,
        "warning" => MessageBoxIcon::Warning,
        "question" => MessageBoxIcon::Question,
        "information" => MessageBoxIcon::Information,
        _ => MessageBoxIcon::None,
    }
}

/// The name of a message box answer as the uploaders read it (the original `DialogResult` members).
fn get_result_name(result: MessageBoxResult) -> &'static str {
    // One name per button
    match result {
        MessageBoxResult::Ok => "OK",
        MessageBoxResult::Cancel => "Cancel",
        MessageBoxResult::Abort => "Abort",
        MessageBoxResult::Retry => "Retry",
        MessageBoxResult::Ignore => "Ignore",
        MessageBoxResult::Yes => "Yes",
        MessageBoxResult::No => "No",
        MessageBoxResult::TryAgain => "TryAgain",
        MessageBoxResult::Continue => "Continue",
    }
}

/// A one-member-per-pair object value.
fn get_object(pairs: &[(&str, &str)]) -> Value {
    let mut object = Object::new();
    // Each pair in order
    for (key, text) in pairs {
        object.insert(*key, Value::String((*text).to_owned()));
    }
    Value::Object(object)
}

/// What the waiting upload thread gets for an answer of the shell; `None` is "cancelled" (Cancel, Esc, a closed window).
fn get_reply(answer: &PromptAnswer) -> Option<Value> {
    // One arm per answer an uploader's question can end with
    match answer {
        PromptAnswer::ParserSelect(text) | PromptAnswer::Input(text) => text.clone().map(Value::String),
        // The output box has nothing to answer; closing it lets the upload go on
        PromptAnswer::Output => Some(Value::Null),
        PromptAnswer::Message(result) => Some(Value::String(get_result_name(*result).to_owned())),
        PromptAnswer::Email(values) => values
            .as_ref()
            .map(|v| get_object(&[("to", &v.to), ("subject", &v.subject), ("body", &v.body)])),
        PromptAnswer::Youtube(values) => values.as_ref().map(|v| {
            get_object(&[
                ("title", &v.title),
                ("description", &v.description),
                ("visibility", &v.visibility),
            ])
        }),
        // Only Trust and continue answers; Cancel upload is "no answer", which leaves the server untrusted
        PromptAnswer::ServerTrust(trusted) => trusted.then_some(Value::Bool(true)),
        // The uploaders ask neither of these
        PromptAnswer::Error(_) | PromptAnswer::Select(_) => None,
    }
}
