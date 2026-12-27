//! Request and response data types shared with `libs/uploaders`, and the header rules.
//!
//! Original: `RequestHelpers`, `Uploader.SendRequest`. Ported from: `$TS interfaces/network.ts` (request/response shapes).

use crate::error::CodecError;
use crate::forms::{Encoding, build_form};
use std::sync::Arc;

/// An HTTP verb.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HttpMethod {
    /// GET.
    Get,
    /// POST.
    Post,
    /// PUT.
    Put,
    /// PATCH.
    Patch,
    /// DELETE.
    Delete,
    /// HEAD.
    Head,
    /// OPTIONS.
    Options,
}

impl HttpMethod {
    /// The upper-case verb as it goes on the wire and into signatures.
    pub fn as_str(self) -> &'static str {
        // One name per verb
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Patch => "PATCH",
            Self::Delete => "DELETE",
            Self::Head => "HEAD",
            Self::Options => "OPTIONS",
        }
    }
}

/// A request body.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Body {
    /// No body.
    #[default]
    Empty,
    /// All bytes in memory, shared from the uploader to the socket: a clone copies no bytes.
    Bytes(Arc<Vec<u8>>),
}

/// A request ready for the platform `Network` trait.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HttpRequest {
    /// The verb.
    pub method: HttpMethod,
    /// Absolute URL.
    pub url: String,
    /// Headers in the order they were added.
    pub headers: Vec<(String, String)>,
    /// The body.
    pub body: Body,
}

/// A response as the transport reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HttpResponse {
    /// Status code.
    pub status: u16,
    /// Headers as received.
    pub headers: Vec<(String, String)>,
    /// Body bytes.
    pub body: Vec<u8>,
}

impl HttpResponse {
    /// True for 2xx.
    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// The body as text (lossy: a response is untrusted input).
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    /// The first header called `name`, compared case-insensitively.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

/// Header rule: a non-empty name and no CR, LF or NUL anywhere (they would split the request).
fn check_header(name: &str, value: &str) -> Result<(), CodecError> {
    let bad = |s: &str| s.contains(['\r', '\n', '\0']);
    // An empty name, or control characters in the name or value
    if name.is_empty() || name.contains(':') || bad(name) || bad(value) {
        return Err(CodecError::InvalidHeader);
    }
    Ok(())
}

impl HttpRequest {
    /// A request without headers or body.
    pub fn new(method: HttpMethod, url: impl Into<String>) -> Self {
        Self {
            method,
            url: url.into(),
            headers: Vec::new(),
            body: Body::Empty,
        }
    }

    /// Adds a header, replacing an existing one of the same name (case-insensitive); invalid headers are refused.
    pub fn with_header(mut self, name: &str, value: &str) -> Result<Self, CodecError> {
        check_header(name, value)?;
        // One header per name: a second call replaces the first
        match self
            .headers
            .iter_mut()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
        {
            Some(slot) => *slot = (name.to_owned(), value.to_owned()),
            None => self.headers.push((name.to_owned(), value.to_owned())),
        }
        Ok(self)
    }

    /// A `POST`-style request with a url-encoded form body and its content type.
    pub fn form(method: HttpMethod, url: impl Into<String>, args: &[(&str, &str)]) -> Self {
        Self {
            method,
            url: url.into(),
            headers: vec![(
                "Content-Type".to_owned(),
                "application/x-www-form-urlencoded".to_owned(),
            )],
            body: Body::Bytes(build_form(args, &Encoding::Standard).into_bytes().into()),
        }
    }

    /// The first header called `name`, compared case-insensitively.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F-UP-01]
    #[test]
    fn header_rules() -> Result<(), CodecError> {
        // A repeated name replaces, whatever its case
        let request = HttpRequest::new(HttpMethod::Get, "https://x/")
            .with_header("Accept", "a")?
            .with_header("accept", "b")?;
        assert_eq!(request.headers, [("accept".to_owned(), "b".to_owned())]);
        assert_eq!(request.header("ACCEPT"), Some("b"));
        // Invalid: CR/LF injection, empty name, colon in the name
        let base = HttpRequest::new(HttpMethod::Get, "https://x/");
        // Each bad header is refused
        for (name, value) in [
            ("A", "x\r\nInjected: 1"),
            ("", "v"),
            ("A:B", "v"),
            ("A\n", "v"),
            ("A", "x\0"),
        ] {
            assert_eq!(
                base.clone().with_header(name, value),
                Err(CodecError::InvalidHeader),
                "{name:?}"
            );
        }
        Ok(())
    }

    /// Covers: [F-UP-01]
    #[test]
    fn forms_and_responses() {
        let request = HttpRequest::form(HttpMethod::Post, "https://p/token", &[("a", "1 2")]);
        assert_eq!(request.body, Body::Bytes(b"a=1%202".to_vec().into()));
        assert_eq!(
            request.header("content-type"),
            Some("application/x-www-form-urlencoded")
        );
        let response = HttpResponse {
            status: 204,
            headers: vec![("X-A".to_owned(), "1".to_owned())],
            body: vec![0xff],
        };
        assert!(response.is_success());
        assert_eq!(response.header("x-a"), Some("1"));
        // A non-UTF-8 body is read lossily, never an error
        assert_eq!(response.text(), "\u{fffd}");
        assert!(
            !HttpResponse {
                status: 400,
                headers: Vec::new(),
                body: Vec::new()
            }
            .is_success()
        );
    }
}
