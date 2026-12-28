//! Shared glue of the destination tests: recorded exchanges (`fixtures/http/<destination>/*.json`) to a [`Replay`] transport.
//!
//! Include with `mod common;` from a test file in `libs/uploaders/tests/`.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::VecDeque;
use std::sync::Mutex;

use serde_json::Value;
use sx_http_codec::{Body, HttpRequest, HttpResponse};
use sx_test_support::http::{Exchange, exchanges, text};
use sx_uploaders::destinations::Env;
use sx_uploaders::destinations::api_keys::ApiKeys;
use sx_uploaders::destinations::ports::Ports;
use sx_uploaders::replay::{Expected, Replay};
use sx_uploaders::request::{Reply, Requester, Transport, TransportError};
use sx_uploaders::types::MapConfig;

/// The texts a recorded request body must contain.
fn body_texts(body: &Value) -> Vec<String> {
    // One arm per body shape of the fixture format
    match body {
        // A text body must appear as it is
        Value::String(text) => vec![text.clone()],
        // A multipart body lists its fields and files
        Value::Object(map) if map.get("kind").and_then(Value::as_str) == Some("multipart") => {
            let mut out = Vec::new();
            // Each field is `name="k"` then its value after the blank line
            if let Some(fields) = map.get("fields").and_then(Value::as_object) {
                // One text per field
                for (name, value) in fields {
                    out.push(format!("name=\"{name}\"\r\n\r\n{}", value.as_str().unwrap_or("")));
                }
            }
            // Each file is its part header with the file name
            if let Some(files) = map.get("files").and_then(Value::as_array) {
                // One text per file
                for file in files {
                    out.push(format!(
                        "name=\"{}\"; filename=\"{}\"",
                        text(file, "name"),
                        text(file, "filename")
                    ));
                }
            }
            out
        }
        // No body is pinned
        Value::Null => Vec::new(),
        // Any other JSON must appear in its compact form
        other @ (Value::Bool(_) | Value::Number(_) | Value::Array(_) | Value::Object(_)) => {
            vec![other.to_string()]
        }
    }
}

/// Header pairs of a JSON object.
fn pairs_of(value: Option<&Value>) -> Vec<(String, String)> {
    value
        .and_then(Value::as_object)
        .map(|h| {
            h.iter()
                .map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_owned()))
                .collect()
        })
        .unwrap_or_default()
}

/// The exchange of one fixture case as a replay entry.
pub fn expected_of(case: &Exchange) -> Expected {
    let request = &case.request;
    let response = &case.response;
    // A JSON body of the answer is sent as its compact text
    let response_body = match response.get("body") {
        Some(Value::String(s)) => s.clone().into_bytes(),
        Some(Value::Null) | None => Vec::new(),
        Some(other) => other.to_string().into_bytes(),
    };
    Expected {
        method: text(request, "method").to_ascii_uppercase(),
        url: text(request, "url").to_owned(),
        query: request.get("query").and_then(Value::as_str).map(str::to_owned),
        headers: pairs_of(request.get("headers")),
        body_contains: body_texts(request.get("body").unwrap_or(&Value::Null)),
        status: response
            .get("status")
            .and_then(Value::as_u64)
            .map_or(200, |s| s as u16),
        response_headers: pairs_of(response.get("headers")),
        response_body,
    }
}

/// A replay of every case of `destination` in file-name order (several cases form one multi-request flow).
pub fn replay_of(destination: &str) -> Replay {
    Replay::new(exchanges(destination).unwrap().iter().map(expected_of).collect())
}

/// A replay of one case.
pub fn replay_case(case: &Exchange) -> Replay {
    Replay::new(vec![expected_of(case)])
}

/// A deterministic unit-float source for boundaries.
pub fn zero() -> f64 {
    0.0
}

/// The clock of the destination tests (`NOW` of the `$TS` helpers).
pub const NOW: u64 = 1_700_000_000_000;

/// One scripted answer of the fake server.
#[derive(Clone, Debug)]
pub struct Answer {
    pub status: u16,
    pub body: String,
    pub headers: Vec<(String, String)>,
    /// The final address after redirects; the request's own when unset.
    pub url: Option<String>,
}

/// A 200 answer with a body.
pub fn ok(body: impl Into<String>) -> Answer {
    Answer {
        status: 200,
        body: body.into(),
        headers: Vec::new(),
        url: None,
    }
}

/// An answer with a status and a body.
pub fn status(code: u16, body: impl Into<String>) -> Answer {
    Answer {
        status: code,
        body: body.into(),
        headers: Vec::new(),
        url: None,
    }
}

/// An answer that came from a redirect to `url`.
pub fn with_url(mut answer: Answer, url: &str) -> Answer {
    answer.url = Some(url.to_owned());
    answer
}

/// An answer with a header.
pub fn with_header(mut answer: Answer, name: &str, value: &str) -> Answer {
    answer.headers.push((name.to_owned(), value.to_owned()));
    answer
}

/// A request as the destination sent it.
#[derive(Clone, Debug)]
pub struct Sent {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub bytes: Vec<u8>,
}

impl Sent {
    /// The body as text.
    pub fn body(&self) -> String {
        String::from_utf8_lossy(&self.bytes).into_owned()
    }

    /// A header by case-insensitive name.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// The text of a multipart field.
    pub fn field(&self, name: &str) -> Option<String> {
        field_of(&self.body(), name)
    }
}

/// The text of a multipart field in a recorded body (`$TS` `fieldOf`).
pub fn field_of(body: &str, name: &str) -> Option<String> {
    let marker = format!("name=\"{name}\"\r\n\r\n");
    let start = body.find(&marker)? + marker.len();
    Some(body[start..].split('\r').next().unwrap_or("").to_owned())
}

/// The fake server: answers in order (200 with an empty body when the script runs out) and records every request.
pub struct Script {
    answers: Mutex<VecDeque<Answer>>,
    sent: Mutex<Vec<Sent>>,
}

impl Script {
    pub fn new(answers: Vec<Answer>) -> Self {
        Self {
            answers: Mutex::new(answers.into()),
            sent: Mutex::new(Vec::new()),
        }
    }

    pub fn sent(&self) -> Vec<Sent> {
        self.sent.lock().unwrap().clone()
    }
}

impl Transport for Script {
    fn send(
        &self,
        request: &HttpRequest,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<Reply, TransportError> {
        // Only byte bodies exist in these fakes
        let bytes = match &request.body {
            Body::Bytes(b) => (**b).clone(),
            Body::Empty => Vec::new(),
        };
        progress(bytes.len() as u64, bytes.len() as u64);
        self.sent.lock().unwrap().push(Sent {
            method: request.method.as_str().to_owned(),
            url: request.url.clone(),
            headers: request.headers.clone(),
            bytes,
        });
        let answer = self.answers.lock().unwrap().pop_front().unwrap_or_else(|| ok(""));
        let answer_url = answer.url.clone();
        Ok(Reply {
            response: HttpResponse {
                status: answer.status,
                headers: answer.headers,
                body: answer.body.into_bytes(),
            },
            url: answer_url.unwrap_or_else(|| request.url.clone()),
        })
    }
}

/// A server that answers the scripted replies and then reports the user's stop on every further request.
pub struct StopAfter {
    script: Script,
    remaining: Mutex<usize>,
}

impl StopAfter {
    pub fn new(answers: Vec<Answer>) -> Self {
        let remaining = answers.len();
        Self {
            script: Script::new(answers),
            remaining: Mutex::new(remaining),
        }
    }
}

impl Transport for StopAfter {
    fn send(
        &self,
        request: &HttpRequest,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<Reply, TransportError> {
        let mut left = self.remaining.lock().unwrap();
        // The scripted answers are used up: the stop arrives
        if *left == 0 {
            return Err(TransportError::Cancelled);
        }
        *left -= 1;
        self.script.send(request, progress)
    }
}

/// Everything one destination run needs; `run` builds the [`Env`] over it.
pub struct Harness {
    pub script: Script,
    pub config: MapConfig,
    pub keys: ApiKeys,
    pub saved: Mutex<Vec<(String, String)>>,
    pub early: Mutex<Vec<String>>,
    /// The waits the destination asked for (the fake never sleeps).
    pub waits: Mutex<Vec<u64>>,
    /// The (position, total) reports of polled work.
    pub progress: Mutex<Vec<(u64, u64)>>,
    pub now_ms: u64,
}

impl Harness {
    pub fn new(answers: Vec<Answer>, config: &[(&str, &str)]) -> Self {
        Self {
            script: Script::new(answers),
            config: MapConfig::from_pairs(config),
            keys: ApiKeys::default(),
            saved: Mutex::new(Vec::new()),
            early: Mutex::new(Vec::new()),
            waits: Mutex::new(Vec::new()),
            progress: Mutex::new(Vec::new()),
            now_ms: NOW,
        }
    }

    pub fn with_keys(mut self, keys: ApiKeys) -> Self {
        self.keys = keys;
        self
    }

    /// Runs `f` with an env over the fake server, a fixed random source, no sleeping and a recording `save`.
    pub fn run<R>(&self, f: impl FnOnce(&Env<'_>) -> R) -> R {
        self.run_with(Ports::default(), f)
    }

    /// [`Harness::run`] with the host's ports (browser, FTP, SMTP, files, windows).
    pub fn run_with<R>(&self, ports: Ports<'_>, f: impl FnOnce(&Env<'_>) -> R) -> R {
        let save = |key: &str, value: &str| {
            self.saved
                .lock()
                .unwrap()
                .push((key.to_owned(), value.to_owned()));
            // Writes go behind a mutex so the destination closures can stay shared
        };
        let early = |url: &str| self.early.lock().unwrap().push(url.to_owned());
        let report = |position: u64, total: u64| self.progress.lock().unwrap().push((position, total));
        run_env(
            &self.script,
            &self.config,
            &self.keys,
            self.now_ms,
            Hooks {
                save: &save,
                early: Some(&early),
                progress: Some(&report),
                ports,
            },
            &self.waits,
            f,
        )
    }

    /// The last saved text of a settings key.
    pub fn saved(&self, key: &str) -> Option<String> {
        self.saved
            .lock()
            .unwrap()
            .iter()
            .rev()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
    }
}

/// The ISO text of `NOW` plus `delta_ms`.
pub fn iso_at(delta_ms: i64) -> String {
    sx_http_codec::time::format_iso_utc(NOW as i64 + delta_ms)
}

/// Runs `f` with an env over any transport (a recorded replay, for example); settings saves are dropped.
pub fn run_over<R>(
    transport: &dyn Transport,
    config: &MapConfig,
    keys: &ApiKeys,
    f: impl FnOnce(&Env<'_>) -> R,
) -> R {
    let waits = Mutex::new(Vec::new());
    run_env(
        transport,
        config,
        keys,
        NOW,
        Hooks {
            save: &|_: &str, _: &str| {},
            early: None,
            progress: None,
            ports: Ports::default(),
        },
        &waits,
        f,
    )
}

/// The observers of one operation: settings saves, the early URL and the progress.
struct Hooks<'a> {
    save: &'a dyn Fn(&str, &str),
    early: Option<&'a dyn Fn(&str)>,
    progress: Option<&'a dyn Fn(u64, u64)>,
    ports: Ports<'a>,
}

/// Builds the env of one operation.
fn run_env<R>(
    transport: &dyn Transport,
    config: &MapConfig,
    keys: &ApiKeys,
    now_ms: u64,
    hooks: Hooks<'_>,
    waits: &Mutex<Vec<u64>>,
    f: impl FnOnce(&Env<'_>) -> R,
) -> R {
    // The env of one operation: fixed random source, no waiting
    let requester = Requester::new(transport, zero);
    let random = || 0.5_f64;
    // The waits are recorded, never slept
    let sleep = |ms: u64| waits.lock().unwrap().push(ms);
    let env = Env {
        requester: &requester,
        config,
        keys,
        now_ms,
        random: &random,
        sleep: &sleep,
        save: hooks.save,
        on_early_url: hooks.early,
        on_progress: hooks.progress,
        ports: hooks.ports,
    };
    f(&env)
}

/// A mail sender that records every mail and server, or fails with a text.
pub struct FakeMailer {
    pub sent: Mutex<
        Vec<(
            sx_uploaders::destinations::ports::Mail,
            sx_uploaders::destinations::ports::SmtpServer,
        )>,
    >,
    pub fail_with: Option<String>,
}

impl FakeMailer {
    pub fn new(fail_with: Option<&str>) -> Self {
        Self {
            sent: Mutex::new(Vec::new()),
            fail_with: fail_with.map(str::to_owned),
        }
    }
}

impl sx_uploaders::destinations::ports::Mailer for FakeMailer {
    fn send(
        &self,
        mail: &sx_uploaders::destinations::ports::Mail,
        server: &sx_uploaders::destinations::ports::SmtpServer,
    ) -> Result<(), sx_uploaders::destinations::ports::PortError> {
        // A scripted failure stands in for a refused login
        if let Some(text) = &self.fail_with {
            return Err(sx_uploaders::destinations::ports::PortError::new(text));
        }
        self.sent.lock().unwrap().push((mail.clone(), server.clone()));
        Ok(())
    }
}

/// Scripted answers of the user's windows; every window records what it was asked.
#[derive(Default)]
pub struct FakePrompts {
    pub email: Option<Option<sx_uploaders::destinations::ports::EmailDetails>>,
    pub video: Option<Option<sx_uploaders::destinations::ports::VideoDetails>>,
    pub trust: Option<bool>,
    pub confirm: Option<bool>,
    pub asked: Mutex<Vec<String>>,
}

impl sx_uploaders::destinations::ports::Prompts for FakePrompts {
    fn email_window(
        &self,
        defaults: &sx_uploaders::destinations::ports::EmailDetails,
    ) -> sx_uploaders::destinations::ports::Asked<sx_uploaders::destinations::ports::EmailDetails> {
        self.asked.lock().unwrap().push(format!(
            "email {}|{}|{}",
            defaults.to, defaults.subject, defaults.body
        ));
        ask(&self.email)
    }

    fn youtube_options(
        &self,
        defaults: &sx_uploaders::destinations::ports::VideoDetails,
    ) -> sx_uploaders::destinations::ports::Asked<sx_uploaders::destinations::ports::VideoDetails> {
        self.asked
            .lock()
            .unwrap()
            .push(format!("video {}|{}", defaults.title, defaults.visibility));
        ask(&self.video)
    }

    fn trust_server(
        &self,
        request: &sx_uploaders::destinations::ports::TrustRequest,
    ) -> sx_uploaders::destinations::ports::Asked<bool> {
        self.asked.lock().unwrap().push(format!(
            "trust {} {} {}:{} {} {}",
            request.kind, request.host, request.host, request.port, request.fingerprint, request.pinned
        ));
        match self.trust {
            Some(answer) => sx_uploaders::destinations::ports::Asked::Given(answer),
            None => sx_uploaders::destinations::ports::Asked::Unavailable,
        }
    }

    fn confirm(&self, _title: &str, _text: &str) -> sx_uploaders::destinations::ports::Asked<bool> {
        self.asked.lock().unwrap().push("confirm".to_owned());
        match self.confirm {
            Some(answer) => sx_uploaders::destinations::ports::Asked::Given(answer),
            None => sx_uploaders::destinations::ports::Asked::Unavailable,
        }
    }
}

/// A window's scripted answer: none = no such window, `Some(None)` = closed.
fn ask<T: Clone>(scripted: &Option<Option<T>>) -> sx_uploaders::destinations::ports::Asked<T> {
    // Three states of a window
    match scripted {
        None => sx_uploaders::destinations::ports::Asked::Unavailable,
        Some(None) => sx_uploaders::destinations::ports::Asked::Closed,
        Some(Some(answer)) => sx_uploaders::destinations::ports::Asked::Given(answer.clone()),
    }
}
