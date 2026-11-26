//! Collected errors of one upload and the mapping from HTTP status to the typed errors.
//!
//! Original: `UploaderErrorManager`, `UploaderErrorInfo`, `Uploader.ProcessError`. Ported from: `$TS uploaders/errors.ts`.
//! The texts carry the request URL, status, headers and response body, so they are for the user's debug view only:
//! they never go to a log (convention §13). The redacted excerpt of the kernel error is added by the caller.

use crate::types::ResponseInfo;

/// The title of an error without one.
pub const DEFAULT_ERROR_TITLE: &str = "Error";

/// One collected error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UploaderErrorInfo {
    /// A short heading.
    pub title: String,
    /// The error text.
    pub text: String,
}

/// Original: `UploaderErrorManager`: an ordered list of error texts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UploaderErrors {
    list: Vec<UploaderErrorInfo>,
}

impl UploaderErrors {
    /// An empty list.
    pub fn new() -> Self {
        Self::default()
    }

    /// The errors in order.
    pub fn list(&self) -> &[UploaderErrorInfo] {
        &self.list
    }

    /// How many errors were collected.
    pub fn count(&self) -> usize {
        self.list.len()
    }

    /// Appends an error; the title defaults to "Error".
    pub fn add(&mut self, text: &str, title: Option<&str>) {
        self.list.push(Self::info(text, title));
    }

    /// Original: `AddFirst`: a more important error goes in front.
    pub fn add_first(&mut self, text: &str, title: Option<&str>) {
        self.list.insert(0, Self::info(text, title));
    }

    /// Original: `Add(UploaderErrorManager)`: appends the other list.
    pub fn add_all(&mut self, other: &UploaderErrors) {
        self.list.extend(other.list.iter().cloned());
    }

    /// The texts joined by a blank line (Original: `ToString`).
    pub fn to_text(&self) -> String {
        self.list
            .iter()
            .map(|e| e.text.as_str())
            .collect::<Vec<_>>()
            .join("\n\n")
    }

    fn info(text: &str, title: Option<&str>) -> UploaderErrorInfo {
        UploaderErrorInfo {
            title: title.unwrap_or(DEFAULT_ERROR_TITLE).to_owned(),
            text: text.to_owned(),
        }
    }
}

/// Original: `ProcessError`: the message with the request URL and, when a response arrived, its status, headers and body.
pub fn describe_upload_error(message: &str, request_url: &str, response: Option<&ResponseInfo>) -> String {
    let mut lines: Vec<String> = vec!["Error message:".to_owned(), message.to_owned()];
    // The URL that was requested
    if !request_url.is_empty() {
        lines.extend(["".to_owned(), "Request URL:".to_owned(), request_url.to_owned()]);
    }
    // What the server answered
    if let Some(response) = response {
        lines.extend([
            "".to_owned(),
            "Status code:".to_owned(),
            format!("({}) {}", response.status_code, response.status_description),
        ]);
        // A redirect target differs from the request URL
        if !response.response_url.is_empty() && response.response_url != request_url {
            lines.extend([
                "".to_owned(),
                "Response URL:".to_owned(),
                response.response_url.clone(),
            ]);
        }
        let headers: Vec<String> = response
            .headers
            .iter()
            .map(|(k, v)| format!("{k}: {v}"))
            .collect();
        // Headers are shown when there are any
        if !headers.is_empty() {
            lines.extend(["".to_owned(), "Headers:".to_owned(), headers.join("\n")]);
        }
        lines.extend([
            "".to_owned(),
            "Response text:".to_owned(),
            response.response_text.clone(),
        ]);
    }
    lines.join("\n")
}

/// The typed error a failed response stands for.
#[derive(Clone, Debug, PartialEq)]
pub enum UploadErrorKind {
    /// 401 and 403: the credentials were refused.
    Auth {
        /// The error text.
        message: String,
    },
    /// 402, 413 and 507: the account has no room left.
    Quota {
        /// The error text.
        message: String,
    },
    /// 429: too many requests.
    RateLimit {
        /// The error text.
        message: String,
        /// The `Retry-After` seconds, when the server sent a number.
        retry_after_seconds: Option<f64>,
    },
    /// Any other failure.
    Upload {
        /// The destination id.
        destination: String,
        /// The error text.
        message: String,
        /// The HTTP status.
        status: u16,
    },
}

/// The `Retry-After` value in seconds; JS `Number()` reads a blank as 0 and a non-number (a date) as none.
fn retry_after_seconds(headers: &[(String, String)]) -> Option<f64> {
    // Header names are case-insensitive
    let value = headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("retry-after"))
        .map(|(_, v)| v.trim())?;
    // A blank value is 0 like `Number("")`
    if value.is_empty() {
        return Some(0.0);
    }
    value.parse::<f64>().ok().filter(|seconds| seconds.is_finite())
}

/// The typed error of a failed response: 401/403 auth, 402/413/507 quota, 429 rate limit (with Retry-After), the rest an upload error.
pub fn error_for_status(
    destination_id: &str,
    status: u16,
    headers: &[(String, String)],
    message: &str,
) -> UploadErrorKind {
    let message = message.to_owned();
    // One kind per status class
    match status {
        // Credentials were refused
        401 | 403 => UploadErrorKind::Auth { message },
        // The account has no room left
        402 | 413 | 507 => UploadErrorKind::Quota { message },
        // Too many requests: the server may say when to retry
        429 => UploadErrorKind::RateLimit {
            message,
            retry_after_seconds: retry_after_seconds(headers),
        },
        _ => UploadErrorKind::Upload {
            destination: destination_id.to_owned(),
            message,
            status,
        },
    }
}
