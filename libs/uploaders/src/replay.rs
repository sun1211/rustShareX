//! A [`Transport`] that replays recorded exchanges in order, for destination tests and the E2E mock.
//!
//! Original: none. Ported from: `$TS packages/core/src/testing/fakes/recording-http.ts`.
//! A request that differs from the next exchange answers a transport failure that names the difference, so the destination
//! under test collects it as an error and the test fails on its assertions.

use std::collections::VecDeque;
use std::sync::Mutex;

use sx_http_codec::{Body, HttpMethod, HttpRequest, HttpResponse};

use crate::request::{Reply, Transport, TransportError};

/// One exchange: what the request must look like and what to answer.
#[derive(Clone, Debug, Default)]
pub struct Expected {
    /// The verb, in upper case.
    pub method: String,
    /// The URL; compared without its query unless `query` is set.
    pub url: String,
    /// The query string the request must carry (`a=1&b=2`, order-free); `None` accepts any.
    pub query: Option<String>,
    /// Headers that must be present (names compared case-insensitively, values exactly).
    pub headers: Vec<(String, String)>,
    /// Texts the body must contain.
    pub body_contains: Vec<String>,
    /// The answer's status.
    pub status: u16,
    /// The answer's headers.
    pub response_headers: Vec<(String, String)>,
    /// The answer's body.
    pub response_body: Vec<u8>,
}

/// Replays [`Expected`] exchanges in order and records what was sent.
pub struct Replay {
    queue: Mutex<VecDeque<Expected>>,
    sent: Mutex<Vec<HttpRequest>>,
}

impl Replay {
    /// A replay of `exchanges`.
    pub fn new(exchanges: Vec<Expected>) -> Self {
        Self {
            queue: Mutex::new(exchanges.into()),
            sent: Mutex::new(Vec::new()),
        }
    }

    /// The requests received so far.
    pub fn sent(&self) -> Vec<HttpRequest> {
        self.sent.lock().map(|s| s.clone()).unwrap_or_default()
    }

    /// The exchanges nobody asked for (a test asserts this is empty).
    pub fn unused(&self) -> Vec<String> {
        self.queue
            .lock()
            .map(|q| q.iter().map(|e| format!("{} {}", e.method, e.url)).collect())
            .unwrap_or_default()
    }
}

/// The URL without its query and fragment.
fn path_of(url: &str) -> &str {
    url.split(['?', '#']).next().unwrap_or(url)
}

/// The query pairs of a URL, sorted so order does not matter.
fn sorted_query(url: &str) -> Vec<String> {
    let mut pairs: Vec<String> = url
        .split_once('?')
        .map(|(_, q)| q.split('#').next().unwrap_or(q))
        .unwrap_or("")
        .split('&')
        .filter(|p| !p.is_empty())
        .map(str::to_owned)
        .collect();
    pairs.sort();
    pairs
}

/// Why `request` is not `expected`, or `None` when it is.
fn difference(expected: &Expected, request: &HttpRequest) -> Option<String> {
    // The verb must match
    if expected.method != request.method.as_str() {
        return Some(format!(
            "expected {} got {}",
            expected.method,
            request.method.as_str()
        ));
    }
    // The URL must match without its query
    if path_of(&expected.url) != path_of(&request.url) {
        return Some(format!(
            "expected URL {} got {}",
            path_of(&expected.url),
            path_of(&request.url)
        ));
    }
    // The query is compared only when the exchange pins one
    if let Some(query) = &expected.query {
        let want = sorted_query(&format!("?{query}"));
        // Order-free comparison of the pairs
        if want != sorted_query(&request.url) {
            return Some(format!(
                "expected query {query} got {:?}",
                sorted_query(&request.url)
            ));
        }
    }
    // Every pinned header must be present with its value
    for (name, value) in &expected.headers {
        // A missing or different header is the first difference
        if request.header(name) != Some(value.as_str()) {
            return Some(format!(
                "header {name}: expected {value} got {:?}",
                request.header(name)
            ));
        }
    }
    // The body as text for the contains checks
    let body = match &request.body {
        Body::Bytes(bytes) => String::from_utf8_lossy(bytes).into_owned(),
        Body::Empty => String::new(),
    };
    // Every pinned body text must appear
    for text in &expected.body_contains {
        // A missing text is the first difference
        if !body.contains(text.as_str()) {
            return Some(format!("body does not contain {text:?}"));
        }
    }
    None
}

impl Transport for Replay {
    fn send(
        &self,
        request: &HttpRequest,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<Reply, TransportError> {
        // Record the request for the test to inspect
        if let Ok(mut sent) = self.sent.lock() {
            sent.push(request.clone());
        }
        // The whole body goes out in one step
        if let Body::Bytes(bytes) = &request.body {
            let length = bytes.len() as u64;
            progress(length, length);
        }
        let next = self.queue.lock().ok().and_then(|mut q| q.pop_front());
        // No exchange left: an unexpected request
        let Some(expected) = next else {
            return Err(TransportError::Failed(format!(
                "unexpected request {} {}",
                request.method.as_str(),
                path_of(&request.url)
            )));
        };
        // A differing request names the difference
        if let Some(why) = difference(&expected, request) {
            return Err(TransportError::Failed(format!("request mismatch: {why}")));
        }
        Ok(Reply {
            response: HttpResponse {
                status: expected.status,
                headers: expected.response_headers,
                body: expected.response_body,
            },
            url: request.url.clone(),
        })
    }
}

/// The verb of a text (`GET`, `post`, …).
pub fn parse_method(text: &str) -> Option<HttpMethod> {
    // One arm per verb, case-insensitive
    match text.to_ascii_uppercase().as_str() {
        "GET" => Some(HttpMethod::Get),
        "POST" => Some(HttpMethod::Post),
        "PUT" => Some(HttpMethod::Put),
        "PATCH" => Some(HttpMethod::Patch),
        "DELETE" => Some(HttpMethod::Delete),
        "HEAD" => Some(HttpMethod::Head),
        "OPTIONS" => Some(HttpMethod::Options),
        _ => None,
    }
}
