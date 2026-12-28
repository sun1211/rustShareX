//! The request helpers every destination uses: query strings, url-encoded and multipart bodies, file and range uploads.
//!
//! Original: `BaseUploaders/Uploader.cs` (`SendRequest*`, `GetResponse`, `ProcessError`). Ported from:
//! `$TS packages/core/src/features/uploaders/request.ts`.
//!
//! A request that fails is not an `Err`: its text goes to [`Requester::errors`] and the call answers `None`, as the original
//! does, so a destination checks its result and the pipeline shows the collected errors. Only a stopped upload is an `Err`
//! ([`Cancelled`]). The wire is the [`Transport`] trait, which the platform `HttpClient` implements in the feature layer, so
//! this crate stays free of the operating system.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use sx_http_codec::content_types::get_mime_type;
use sx_http_codec::multipart::{File, FileBody, Part, create_multipart};
use sx_http_codec::url_encoding::url_encode;
use sx_http_codec::{Body, HttpMethod, HttpRequest, HttpResponse};

use crate::errors::{UploaderErrors, describe_upload_error};
use crate::types::{ResponseInfo, UploadResult};

/// Original: `RequestHelpers.ContentTypeURLEncoded`.
pub const CONTENT_TYPE_URL_ENCODED: &str = "application/x-www-form-urlencoded";
/// Original: `RequestHelpers.ContentTypeJSON`.
pub const CONTENT_TYPE_JSON: &str = "application/json";
/// Original: `RequestHelpers.ContentTypeXML`.
pub const CONTENT_TYPE_XML: &str = "application/xml";
/// Original: `RequestHelpers.ContentTypeOctetStream`.
pub const CONTENT_TYPE_OCTET_STREAM: &str = "application/octet-stream";

/// The upload was stopped; the only failure a request raises instead of collecting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cancelled;

/// Why the transport could not deliver a request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TransportError {
    /// The user stopped the upload.
    Cancelled,
    /// The network failed (text for the error list; it holds no secret).
    Failed(String),
}

/// A response with the final URL, which the codec type does not carry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    /// Status, headers and body.
    pub response: HttpResponse,
    /// The URL after redirects; empty when the transport does not know.
    pub url: String,
}

/// Sends one request. The platform `HttpClient` implements it in the feature layer; tests use a replay of recorded exchanges.
pub trait Transport {
    /// Sends `request`; `progress` is called with (bytes sent, total) while the body goes out.
    fn send(
        &self,
        request: &HttpRequest,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<Reply, TransportError>;
}

/// Characters .NET's `HttpUtility.UrlEncode` leaves alone besides letters and digits.
const HTTP_UTILITY_SAFE: &[u8] = b"-_.!*()";

/// Original: `HttpUtility.UrlEncode`: UTF-8 bytes, space as `+`, lower-case hex, and `-_.!*()` kept.
pub fn http_utility_url_encode(text: &str) -> String {
    let mut out = String::new();
    // Encode each UTF-8 byte
    for &byte in text.as_bytes() {
        // Letters, digits and the few punctuation marks stay
        if byte.is_ascii_alphanumeric() || HTTP_UTILITY_SAFE.contains(&byte) {
            out.push(char::from(byte));
        } else if byte == b' ' {
            // A space is a plus sign
            out.push('+');
        } else {
            // Everything else is percent-encoded in lower case
            out.push_str(&format!("%{byte:02x}"));
        }
    }
    out
}

/// Original: `URLHelpers.CreateQueryString`: `key=value` pairs; a key with an empty value is written bare.
pub fn create_query_string(args: &[(&str, &str)], custom_encoding: bool) -> String {
    args.iter()
        .map(|(key, value)| {
            // A bare key has no equals sign
            if value.is_empty() {
                (*key).to_owned()
            } else if custom_encoding {
                // The ShareX encoder (percent-encoding with %20)
                format!("{key}={}", url_encode(value, false))
            } else {
                format!("{key}={}", http_utility_url_encode(value))
            }
        })
        .collect::<Vec<_>>()
        .join("&")
}

/// Original: `URLHelpers.CreateQueryString(url, args)`: the query is appended with `?` or `&`.
pub fn with_query(url: &str, args: &[(&str, &str)], custom_encoding: bool) -> String {
    let query = create_query_string(args, custom_encoding);
    // Nothing to add
    if query.is_empty() {
        return url.to_owned();
    }
    // `&` continues an existing query, `?` starts one
    let joiner = if url.contains('?') { '&' } else { '?' };
    format!("{url}{joiner}{query}")
}

/// The reason phrase of a status code (empty for an unknown one).
pub fn status_phrase(status: u16) -> &'static str {
    // The phrases `HttpStatusCode` names
    match status {
        200 => "OK",
        201 => "Created",
        202 => "Accepted",
        204 => "No Content",
        301 => "Moved Permanently",
        302 => "Found",
        304 => "Not Modified",
        307 => "Temporary Redirect",
        308 => "Permanent Redirect",
        400 => "Bad Request",
        401 => "Unauthorized",
        402 => "Payment Required",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        410 => "Gone",
        413 => "Payload Too Large",
        415 => "Unsupported Media Type",
        422 => "Unprocessable Entity",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        501 => "Not Implemented",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        504 => "Gateway Timeout",
        507 => "Insufficient Storage",
        _ => "",
    }
}

/// A random boundary of 20 dashes and 32 hex digits (Original: `RequestHelpers.CreateBoundary`).
pub fn create_boundary(random: &dyn Fn() -> f64) -> String {
    let mut hex = String::new();
    // 32 hex digits
    for _ in 0..32 {
        // The unit float scaled to 0..16 picks one digit
        let digit = (random() * 16.0).floor().clamp(0.0, 15.0) as u32;
        hex.push(char::from_digit(digit, 16).unwrap_or('0'));
    }
    format!("{}{hex}", "-".repeat(20))
}

/// What one request may carry besides its URL (Original: the optional arguments of `SendRequestAsync`).
#[derive(Clone, Debug, Default)]
pub struct RequestOptions {
    /// Query arguments.
    pub args: Vec<(String, String)>,
    /// Headers.
    pub headers: Vec<(String, String)>,
    /// Cookies sent in one `Cookie` header, after a `Cookie` header given in `headers`.
    pub cookies: Vec<(String, String)>,
    /// The body; sending it copies no bytes.
    pub body: Arc<Vec<u8>>,
    /// Sets `Content-Type` when not empty.
    pub content_type: String,
    /// Original: `allowNon2xxResponses`: a non-success status is returned, not turned into an error.
    pub allow_non_2xx: bool,
}

/// What a file upload may carry besides the file (Original: the optional arguments of `SendRequestFileAsync`).
#[derive(Clone, Debug, Default)]
pub struct FileOptions {
    /// Form fields sent before the file.
    pub args: Vec<(String, String)>,
    /// Headers.
    pub headers: Vec<(String, String)>,
    /// Cookies.
    pub cookies: Vec<(String, String)>,
    /// The verb; `POST` when `None`.
    pub method: Option<HttpMethod>,
    /// Replaces the media type of the multipart body (the boundary parameter is kept).
    pub content_type: Option<String>,
    /// Multipart/related: the metadata part (Google Drive) instead of form fields.
    pub related_data: Option<String>,
}

/// The requester of one upload operation.
pub struct Requester<'a> {
    transport: &'a dyn Transport,
    random: Box<dyn Fn() -> f64 + 'a>,
    on_progress: Option<&'a (dyn Fn(u64, u64) + Sync)>,
    errors: Mutex<UploaderErrors>,
    last: Mutex<Option<ResponseInfo>>,
    /// The raw body of the last answer (binary answers such as MEGA's completion token are not text).
    last_bytes: Mutex<Vec<u8>>,
    /// Original: `ReturnResponseOnError`: a failed file upload still carries the response text.
    return_response_on_error: AtomicBool,
}

impl<'a> Requester<'a> {
    /// A requester over `transport`; `random` makes the multipart boundaries.
    pub fn new(transport: &'a dyn Transport, random: impl Fn() -> f64 + 'a) -> Self {
        Self {
            transport,
            random: Box::new(random),
            on_progress: None,
            errors: Mutex::new(UploaderErrors::new()),
            last: Mutex::new(None),
            last_bytes: Mutex::new(Vec::new()),
            return_response_on_error: AtomicBool::new(false),
        }
    }

    /// Reports (bytes sent, total) of every body to `listener`.
    pub fn with_progress(mut self, listener: &'a (dyn Fn(u64, u64) + Sync)) -> Self {
        self.on_progress = Some(listener);
        self
    }

    /// The errors collected so far.
    pub fn errors(&self) -> UploaderErrors {
        self.errors.lock().map(|e| e.clone()).unwrap_or_default()
    }

    /// Original: `ReturnResponseOnError = value`: a failed file upload keeps the response text (Imgur reads its error from it).
    pub fn set_return_response_on_error(&self, value: bool) {
        self.return_response_on_error.store(value, Ordering::Relaxed);
    }

    /// Whether a failed file upload keeps the response text.
    fn returns_response_on_error(&self) -> bool {
        self.return_response_on_error.load(Ordering::Relaxed)
    }

    /// Original: `Errors.Add`: a destination's own error text goes to the end of the list.
    pub fn add_error(&self, text: &str) {
        // A poisoned lock means another thread panicked; the error is dropped rather than propagating the panic
        if let Ok(mut errors) = self.errors.lock() {
            errors.add(text, None);
        }
    }

    /// Original: `Errors.AddFirst`: the destination's own error goes before the transport's.
    pub fn add_error_first(&self, text: &str) {
        // A poisoned lock means another thread panicked; the error is dropped rather than propagating the panic
        if let Ok(mut errors) = self.errors.lock() {
            errors.add_first(text, None);
        }
    }

    /// The last response, also after a failed request.
    pub fn last(&self) -> Option<ResponseInfo> {
        self.last.lock().ok().and_then(|l| l.clone())
    }

    /// The raw body of the last answer (empty before any answer).
    pub fn last_bytes(&self) -> Vec<u8> {
        self.last_bytes.lock().map(|b| b.clone()).unwrap_or_default()
    }

    /// The failed request's text goes to the errors (Original: `ProcessError`).
    fn fail(&self, message: &str, url: &str, response: Option<&ResponseInfo>) {
        let text = describe_upload_error(message, url, response);
        // A poisoned lock means another thread panicked; the error is dropped rather than propagating the panic
        if let Ok(mut errors) = self.errors.lock() {
            errors.add(&text, None);
        }
    }

    /// Converts a transport reply to the framework's response info.
    fn to_info(reply: &Reply) -> ResponseInfo {
        ResponseInfo {
            status_code: reply.response.status,
            status_description: status_phrase(reply.response.status).to_owned(),
            is_success: reply.response.is_success(),
            response_url: reply.url.clone(),
            headers: reply.response.headers.clone(),
            response_text: reply.response.text(),
        }
    }

    /// Original: `GetResponseAsync`.
    pub fn send(
        &self,
        method: HttpMethod,
        url: &str,
        options: &RequestOptions,
    ) -> Result<Option<ResponseInfo>, Cancelled> {
        let args: Vec<(&str, &str)> = options
            .args
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        let target = with_query(url, &args, false);
        // A new request clears the last response
        if let Ok(mut last) = self.last.lock() {
            *last = None;
        }
        let mut headers = options.headers.clone();
        // Cookies join the Cookie header (Original: `AddCookies`)
        if !options.cookies.is_empty() {
            let own = headers
                .iter()
                .position(|(name, _)| name.eq_ignore_ascii_case("cookie"));
            let mut parts: Vec<String> = Vec::new();
            // An own Cookie header comes first
            if let Some(index) = own {
                let (_, value) = headers.remove(index);
                parts.push(value);
            }
            parts.extend(options.cookies.iter().map(|(k, v)| format!("{k}={v}")));
            parts.retain(|p| !p.is_empty());
            headers.push(("Cookie".to_owned(), parts.join("; ")));
        }
        // A content type given on its own sets the header
        if !options.content_type.is_empty() {
            headers.retain(|(name, _)| !name.eq_ignore_ascii_case("content-type"));
            headers.push(("Content-Type".to_owned(), options.content_type.clone()));
        }
        // No bytes means no body at all
        let body = if options.body.is_empty() {
            Body::Empty
        } else {
            Body::Bytes(Arc::clone(&options.body))
        };
        let request = HttpRequest {
            method,
            url: target.clone(),
            headers,
            body,
        };
        let listener = self.on_progress;
        let mut progress = |sent: u64, total: u64| {
            // Forward to the listener when one is set
            if let Some(report) = listener {
                report(sent, total);
            }
        };
        // A transport failure (network, timeout) becomes an error text; only a stop is returned as `Err`
        match self.transport.send(&request, &mut progress) {
            Err(TransportError::Cancelled) => Err(Cancelled),
            Err(TransportError::Failed(message)) => {
                self.fail(&message, &target, None);
                Ok(None)
            }
            Ok(reply) => {
                let info = Self::to_info(&reply);
                // Remember the response, also a failing one
                if let Ok(mut last) = self.last.lock() {
                    *last = Some(info.clone());
                }
                // The raw body stays available for binary answers
                if let Ok(mut bytes) = self.last_bytes.lock() {
                    *bytes = reply.response.body.clone();
                }
                // A status outside 2xx is an error unless the caller wants the response anyway
                if !info.is_success && !options.allow_non_2xx {
                    let message = format!(
                        "Response status code does not indicate success: {} ({}).",
                        info.status_code, info.status_description
                    );
                    self.fail(&message, &target, Some(&info));
                    // The failure is collected, the caller sees `None`
                    return Ok(None);
                }
                Ok(Some(info))
            }
        }
    }

    /// Original: `SendRequestAsync`: the response text, or `None` on failure.
    pub fn send_text(
        &self,
        method: HttpMethod,
        url: &str,
        options: &RequestOptions,
    ) -> Result<Option<String>, Cancelled> {
        Ok(self.send(method, url, options)?.map(|info| info.response_text))
    }

    /// Original: `SendRequestURLEncodedAsync`.
    pub fn send_url_encoded(
        &self,
        method: HttpMethod,
        url: &str,
        args: &[(&str, &str)],
        headers: &[(&str, &str)],
    ) -> Result<Option<String>, Cancelled> {
        let options = RequestOptions {
            body: create_query_string(args, false).into_bytes().into(),
            content_type: CONTENT_TYPE_URL_ENCODED.to_owned(),
            headers: pairs(headers),
            ..RequestOptions::default()
        };
        self.send_text(method, url, &options)
    }

    /// Original: `SendRequestMultiPartAsync`: text fields only.
    pub fn send_multipart(
        &self,
        url: &str,
        args: &[(&str, &str)],
        headers: &[(&str, &str)],
        method: HttpMethod,
    ) -> Result<Option<String>, Cancelled> {
        let parts: Vec<Part> = args
            .iter()
            // A field without a name is dropped
            .filter(|(name, _)| !name.is_empty())
            .map(|(name, value)| {
                Part::Field(sx_http_codec::multipart::Field {
                    name: (*name).to_owned(),
                    value: (*value).to_owned(),
                })
            })
            .collect();
        let multipart = create_multipart(&parts, &create_boundary(&*self.random));
        let options = RequestOptions {
            body: multipart.to_bytes().unwrap_or_default().into(),
            content_type: multipart.content_type,
            headers: pairs(headers),
            ..RequestOptions::default()
        };
        self.send_text(method, url, &options)
    }

    /// Original: `SendRequestFileAsync`.
    pub fn send_file(
        &self,
        url: &str,
        data: &[u8],
        file_name: &str,
        file_form_name: &str,
        file: &FileOptions,
    ) -> Result<UploadResult, Cancelled> {
        let mut result = UploadResult::new();
        let boundary = create_boundary(&*self.random);
        let mime = get_mime_type(file_name);
        // Related uploads and form uploads build different bodies
        let (body, content_type) = if let Some(related) = &file.related_data {
            // Related uploads send the metadata JSON first, then the file
            let head = format!(
                "--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{related}\r\n--{boundary}\r\nContent-Type: {mime}\r\n\r\n"
            );
            let tail = format!("\r\n--{boundary}--\r\n");
            // The full size at once, so that the buffer never grows
            let mut body = Vec::with_capacity(head.len() + data.len() + tail.len());
            body.extend_from_slice(head.as_bytes());
            body.extend_from_slice(data);
            body.extend_from_slice(tail.as_bytes());
            let media = file.content_type.as_deref().unwrap_or("multipart/related");
            (body, format!("{media}; boundary={boundary}"))
        } else {
            // Form uploads send the fields, then the file
            let mut parts: Vec<Part> = file
                .args
                .iter()
                // A field without a name is dropped
                .filter(|(name, _)| !name.is_empty())
                .map(|(name, value)| {
                    Part::Field(sx_http_codec::multipart::Field {
                        name: name.clone(),
                        value: value.clone(),
                    })
                })
                .collect();
            parts.push(Part::File(File {
                name: file_form_name.to_owned(),
                file_name: file_name.to_owned(),
                content_type: mime.to_owned(),
                // Only its length: `fill` puts the bytes into the body, without a copy in between
                body: FileBody::Stream {
                    length: u64::try_from(data.len()).ok(),
                },
            }));
            let multipart = create_multipart(&parts, &boundary);
            // A custom media type replaces `multipart/form-data` and keeps the boundary
            let content_type = match &file.content_type {
                Some(media) => multipart.content_type.replace("multipart/form-data", media),
                None => multipart.content_type.clone(),
            };
            (multipart.fill(data), content_type)
        };
        let options = RequestOptions {
            body: body.into(),
            content_type,
            headers: file.headers.clone(),
            cookies: file.cookies.clone(),
            ..RequestOptions::default()
        };
        let info = self.send(file.method.unwrap_or(HttpMethod::Post), url, &options)?;
        result.response_info = info.clone().or_else(|| self.last());
        result.response = info.as_ref().map(|i| i.response_text.clone());
        // A response means the request itself worked; the destination decides whether the URL is there
        if let Some(info) = &info {
            result.is_success = !info.response_text.is_empty();
        } else if self.returns_response_on_error() {
            // A failed upload keeps the response text when the caller asked for it
            result.response = self.last().map(|l| l.response_text);
        }
        result.errors = self.errors();
        Ok(result)
    }

    /// Original: `SendRequestFileRangeAsync`: `length` bytes from `position` (all the rest when negative) with a
    /// `Content-Range` header; `PUT` by default.
    pub fn send_file_range(
        &self,
        url: &str,
        data: &[u8],
        file_name: &str,
        position: u64,
        length: i64,
        file: &FileOptions,
    ) -> Result<UploadResult, RangeError> {
        let total = data.len() as u64;
        // 1. The range must lie inside the data
        if position > total {
            return Err(RangeError::Outside);
        }
        let remaining = total - position;
        // A negative length means the rest of the data
        let count = if length < 0 {
            remaining
        } else {
            remaining.min(length as u64)
        };
        let mut headers = file.headers.clone();
        // 2. A non-empty range says which bytes of how many it carries
        if count > 0 {
            headers.push((
                "Content-Range".to_owned(),
                format!("bytes {position}-{}/{total}", position + count - 1),
            ));
        }
        let start = position as usize;
        let options = RequestOptions {
            args: file.args.clone(),
            body: data[start..start + count as usize].to_vec().into(),
            content_type: get_mime_type(file_name).to_owned(),
            headers,
            cookies: file.cookies.clone(),
            ..RequestOptions::default()
        };
        let info = self
            .send(file.method.unwrap_or(HttpMethod::Put), url, &options)
            .map_err(|Cancelled| RangeError::Cancelled)?;
        let mut result = UploadResult::new();
        result.response_info = info.clone().or_else(|| self.last());
        result.response = info.as_ref().map(|i| i.response_text.clone());
        // 3. The original calls any answered request a success (the caller reads the body)
        result.is_success = info.is_some();
        // A failed request can still carry the response text when the caller asked for it
        if info.is_none() && self.returns_response_on_error() {
            result.response = self.last().map(|l| l.response_text);
        }
        result.errors = self.errors();
        Ok(result)
    }

    /// Original: `SendRequestDownloadAsync`: the response bytes, or `None` on failure.
    pub fn download(
        &self,
        method: HttpMethod,
        url: &str,
        options: &RequestOptions,
    ) -> Result<Option<Vec<u8>>, Cancelled> {
        let args: Vec<(&str, &str)> = options
            .args
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        let target = with_query(url, &args, false);
        let request = HttpRequest {
            method,
            url: target.clone(),
            headers: options.headers.clone(),
            body: Body::Empty,
        };
        let mut progress = |_: u64, _: u64| {};
        // A stopped download ends the operation; a transport failure is collected
        match self.transport.send(&request, &mut progress) {
            Err(TransportError::Cancelled) => Err(Cancelled),
            Err(TransportError::Failed(message)) => {
                self.fail(&message, &target, None);
                Ok(None)
            }
            Ok(reply) => {
                let info = Self::to_info(&reply);
                // Remember the response, also a failing one
                if let Ok(mut last) = self.last.lock() {
                    *last = Some(info.clone());
                }
                // A failed download keeps the response for the error text
                if !info.is_success {
                    let message = format!(
                        "Response status code does not indicate success: {} ({}).",
                        info.status_code, info.status_description
                    );
                    self.fail(&message, &target, Some(&info));
                    // The failure is collected, the caller sees `None`
                    return Ok(None);
                }
                Ok(Some(reply.response.body))
            }
        }
    }
}

/// Why a range upload did not run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RangeError {
    /// The range starts outside the data.
    Outside,
    /// The upload was stopped.
    Cancelled,
}

/// Header or field pairs as owned values.
fn pairs(items: &[(&str, &str)]) -> Vec<(String, String)> {
    items
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}
