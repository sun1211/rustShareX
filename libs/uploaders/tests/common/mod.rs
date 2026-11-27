//! Shared glue of the destination tests: recorded exchanges (`fixtures/http/<destination>/*.json`) to a [`Replay`] transport.
//!
//! Include with `mod common;` from a test file in `libs/uploaders/tests/`.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::Value;
use sx_test_support::http::{Exchange, exchanges, text};
use sx_uploaders::replay::{Expected, Replay};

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
